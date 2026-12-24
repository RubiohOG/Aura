//! Persistence for the Google session on macOS. The API serializes transitions.
//! Readers (including playback) never wait on a Keychain call.
mod encrypted;

use super::{FILE, LEGACY, Session};
use crate::vault::mac_session::{self, Credentials, Failure};
use encrypted::Cipher;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use zeroize::Zeroizing;

const SESSION: &str = "google-session.enc";
// A retired legacy item must never be selected if the encrypted file disappears.
const FORMAT: &str = "google-session.format";
const MARKER: &str = "google-session.pending";
const SIGNED_OUT: &str = "signed-out";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Pending {
    Read,
    Write,
    Delete,
    UnsavedLogout,
}

#[derive(Default)]
struct State {
    pending: Option<Pending>,
    manual: bool,
}

pub(crate) struct Storage {
    dir: PathBuf,
    entry: Box<dyn Credentials + Send + Sync>,
    legacy_entry: Box<dyn Credentials + Send + Sync>,
    cipher: Mutex<Option<Cipher>>,
    state: Mutex<State>,
    pub(crate) retrying: AtomicBool,
}

fn remove_file(path: &Path) -> Result<(), Failure> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(Failure::Other),
    }
}

fn read_file(path: &Path) -> Result<Option<Vec<u8>>, Failure> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(Failure::Other),
    }
}

fn decode(bytes: &[u8]) -> Result<Session, Failure> {
    serde_json::from_slice(bytes).map_err(|_| Failure::Other)
}

impl Storage {
    pub(crate) fn new(dir: &Path) -> Self {
        #[cfg(not(test))]
        let entries = (
            mac_session::Entry::session_key(dir),
            mac_session::Entry::new(dir),
        );
        #[cfg(test)]
        let entries = (tests::Fake::default(), tests::Fake::default());
        Self::with_entries(dir, entries.0, entries.1)
    }

    fn with_entries(
        dir: &Path,
        entry: impl Credentials + Send + Sync + 'static,
        legacy: impl Credentials + Send + Sync + 'static,
    ) -> Self {
        Self {
            dir: dir.into(),
            entry: Box::new(entry),
            legacy_entry: Box::new(legacy),
            cipher: Mutex::default(),
            state: Mutex::default(),
            retrying: AtomicBool::new(false),
        }
    }

    pub(crate) fn pending(&self) -> Option<Pending> {
        self.state.lock().unwrap().pending
    }

    pub(crate) fn can_retry(&self, interactive: bool) -> bool {
        let state = self.state.lock().unwrap();
        state.pending.is_some() && (interactive || !state.manual)
    }

    fn failed(&self, pending: Pending, error: Failure, interactive: bool) {
        let mut state = self.state.lock().unwrap();
        state.pending = Some(pending);
        state.manual = interactive || matches!(error, Failure::Denied | Failure::Cancelled);
        log::info!("Google session Keychain operation pending: {pending:?} ({error:?})");
    }

    fn done(&self) {
        *self.state.lock().unwrap() = State::default();
    }

    // Only a random per-login identifier is allowed here. A fresh sign-in changes
    // this BEFORE replacing an entry. Even a crash after that write cannot cause
    // the previous login's deferred deletion to erase the new one.
    fn mark(&self, value: &str) -> Result<(), Failure> {
        encrypted::write(&self.dir.join(MARKER), value.as_bytes())
    }

    fn clean_old_files(&self) -> Result<(), Failure> {
        mac_session::remove_previous_file(&self.dir)?;
        remove_file(&self.dir.join(FILE))?;
        let path = self.dir.join(LEGACY);
        if let Some(bytes) = read_file(&path)? {
            let mut cache: serde_json::Value =
                serde_json::from_slice(&bytes).map_err(|_| Failure::Other)?;
            if let Some(obj) = cache.as_object_mut()
                && obj.remove("auth_cookie").is_some()
            {
                let bytes = serde_json::to_vec(&cache).map_err(|_| Failure::Other)?;
                crate::cache::write_atomic(&path, &bytes).map_err(|_| Failure::Other)?;
            }
        }
        Ok(())
    }

    fn finish(&self) -> Result<(), Failure> {
        if !self
            .dir
            .join(FORMAT)
            .try_exists()
            .map_err(|_| Failure::Other)?
        {
            encrypted::write(&self.dir.join(FORMAT), b"v1")?;
            // A one-time read grant may not cover deletion. Never request a
            // second dialog or go back to that item during cookie rotations.
            if self.legacy_entry.remove(false).is_err() {
                log::info!("Google session legacy cleanup deferred until sign-out");
            }
        }
        self.clean_old_files()?;
        remove_file(&self.dir.join(MARKER))?;
        self.done();
        Ok(())
    }

    fn legacy(&self) -> Result<Option<Session>, Failure> {
        if let Some(bytes) = read_file(&self.dir.join(FILE))? {
            return decode(&bytes).map(Some);
        }
        let Some(bytes) = read_file(&self.dir.join(LEGACY))? else {
            return Ok(None);
        };
        let cache: serde_json::Value =
            serde_json::from_slice(&bytes).map_err(|_| Failure::Other)?;
        let auth = &cache["auth_cookie"];
        let Some(cookie) = auth["cookie"].as_str() else {
            return Ok(None);
        };
        let index = auth["session_index"]
            .as_u64()
            .or_else(|| auth["session_index"].as_str()?.parse().ok())
            .unwrap_or_default();
        Ok(Some(Session::new(
            cookie.to_owned(),
            index as u32,
            auth["channel_syncid"].as_str().map(str::to_owned),
        )))
    }

    pub(crate) fn load(&self, interactive: bool) -> Option<Session> {
        match self.try_load(interactive) {
            Ok(session) => session,
            Err(error) => {
                self.failed(Pending::Read, error, interactive);
                None
            }
        }
    }

    fn try_load(&self, interactive: bool) -> Result<Option<Session>, Failure> {
        let marker = read_file(&self.dir.join(MARKER))?;
        if marker.as_deref() == Some(SIGNED_OUT.as_bytes()) {
            self.delete(interactive);
            return Ok(None);
        }
        let replacing = marker
            .as_deref()
            .map(uuid::Uuid::try_parse_ascii)
            .transpose()
            .map_err(|_| Failure::Other)?;
        if let Some(blob) = read_file(&self.dir.join(SESSION))? {
            // Missing key, wrong key and damaged ciphertext all fail closed.
            let cipher = Cipher::open(&*self.entry, interactive, false)?;
            let session = decode(&cipher.unseal(&blob)?)?;
            if replacing.is_some_and(|id| id.to_string() != session.cache_id()) {
                self.delete(false);
                return Ok(None);
            }
            *self.cipher.lock().unwrap() = Some(cipher);
            self.finish()?;
            log::info!("Google session restored from encrypted file");
            return Ok(Some(session));
        }
        if self
            .dir
            .join(FORMAT)
            .try_exists()
            .map_err(|_| Failure::Other)?
        {
            if replacing.is_some() {
                self.delete(false);
            } else {
                self.done();
            }
            return Ok(None);
        }

        // A denied lookup must never enable a fallback to an older file.
        let saved = self.legacy_entry.read(interactive)?.map(Zeroizing::new);
        let mut current = saved.as_ref().map(|bytes| decode(bytes)).transpose()?;
        if let Some(allowed) = replacing {
            if !current
                .as_ref()
                .is_some_and(|s| s.cache_id() == allowed.to_string())
            {
                self.delete(false);
                return Ok(None);
            }
        } else if let Some(bytes) = mac_session::previous_file(&self.dir)? {
            // Old releases kept the latest rotation here after a failed write.
            current = Some(decode(&Zeroizing::new(bytes))?);
        } else if current.is_none() {
            current = self.legacy()?;
        }
        let Some(mut session) = current else {
            self.done();
            return Ok(None);
        };
        session.add_cache_id();
        // A successful explicit read clears any earlier refusal, so migration
        // can proceed without granting permission for interactive writes.
        self.done();
        // An explicit grant was for the legacy read only.
        if self.save(&session, false) {
            log::info!("Google session migration verified");
        }
        Ok(Some(session))
    }

    pub(crate) fn sign_in(&self, session: &Session) -> bool {
        self.done();
        if self.mark(session.cache_id()).is_err() {
            self.failed(Pending::Write, Failure::Other, false);
            return false;
        }
        self.save(session, false)
    }

    pub(crate) fn save(&self, session: &Session, interactive: bool) -> bool {
        if !interactive && self.state.lock().unwrap().manual {
            return false;
        }
        let result = self.persist(session, interactive);
        if let Err(error) = result {
            self.failed(Pending::Write, error, interactive);
            return false;
        }
        true
    }

    fn persist(&self, session: &Session, interactive: bool) -> Result<(), Failure> {
        let previous = read_file(&self.dir.join(MARKER))?;
        if previous.is_some() && previous.as_deref() != Some(session.cache_id().as_bytes()) {
            return Err(Failure::Other);
        }
        let path = self.dir.join(SESSION);
        let mut cached = self.cipher.lock().unwrap();
        if cached.is_none() {
            let create = previous.is_some() || !path.try_exists().map_err(|_| Failure::Other)?;
            *cached = Some(Cipher::open(&*self.entry, interactive, create)?);
        }
        let cipher = cached.as_ref().ok_or(Failure::Other)?;
        let data = Zeroizing::new(serde_json::to_vec(session).map_err(|_| Failure::Other)?);
        encrypted::write(&path, &cipher.seal(&data)?)?;
        // Never retire a previous login until the replacement on disk is usable.
        if previous.is_some()
            || !self
                .dir
                .join(FORMAT)
                .try_exists()
                .map_err(|_| Failure::Other)?
        {
            let blob = read_file(&path)?.ok_or(Failure::Other)?;
            if cipher.unseal(&blob)? != data {
                return Err(Failure::Other);
            }
            self.finish()?;
        } else {
            self.done();
        }
        log::info!("Google session encrypted file updated");
        Ok(())
    }

    pub(crate) fn begin_logout(&self) -> bool {
        self.cipher.lock().unwrap().take();
        let durable = self.mark(SIGNED_OUT).is_ok();
        *self.state.lock().unwrap() = State {
            pending: Some(if durable {
                Pending::Delete
            } else {
                Pending::UnsavedLogout
            }),
            manual: false,
        };
        if !durable {
            log::error!("Could not persist pending sign-out");
        }
        durable
    }

    pub(crate) fn delete(&self, interactive: bool) {
        // Try both stores even if the disk is full. Never treat a successful
        // file removal as proof that the Keychain item was also removed.
        let durable = self.mark(SIGNED_OUT).is_ok();
        self.cipher.lock().unwrap().take();
        let files = remove_file(&self.dir.join(SESSION)).and(self.clean_old_files());
        let key = self.entry.remove(interactive);
        // Only a user-initiated retry can ask to remove a protected old item.
        let legacy = self.legacy_entry.remove(interactive && key.is_ok());
        let result = key
            .and(legacy)
            .and(files)
            .and_then(|_| remove_file(&self.dir.join(MARKER)));
        match result {
            Ok(()) => self.done(),
            Err(error) => {
                let pending = if durable {
                    Pending::Delete
                } else {
                    Pending::UnsavedLogout
                };
                self.failed(pending, error, interactive);
            }
        }
    }

    pub(crate) fn retry_finished(&self) {
        self.retrying.store(false, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ytmapi::Api;
    use std::sync::Arc;

    #[derive(Default)]
    struct Item {
        bytes: Option<Vec<u8>>,
        failure: Option<Failure>,
        attempts: usize,
        interactive: usize,
        reads: usize,
        writes: usize,
        deletes: usize,
        discard_writes: bool,
        protect_deletion: bool,
    }

    #[derive(Default, Clone)]
    pub(super) struct Fake(Arc<Mutex<Item>>);

    impl Fake {
        fn access(&self, interactive: bool) -> Result<std::sync::MutexGuard<'_, Item>, Failure> {
            let mut item = self.0.lock().unwrap();
            item.attempts += 1;
            item.interactive += usize::from(interactive);
            if let Some(reason) = item.failure {
                return Err(reason);
            }
            Ok(item)
        }

        fn block(&self, error: Option<Failure>) {
            self.0.lock().unwrap().failure = error;
        }
    }

    impl Credentials for Fake {
        fn read(&self, interactive: bool) -> Result<Option<Vec<u8>>, Failure> {
            let mut item = self.access(interactive)?;
            item.reads += 1;
            Ok(item.bytes.clone())
        }
        fn create_key(&self, bytes: &[u8]) -> Result<(), Failure> {
            let mut item = self.access(false)?;
            assert!(item.bytes.is_none());
            item.writes += 1;
            if !item.discard_writes {
                item.bytes = Some(bytes.to_vec());
            }
            Ok(())
        }
        fn remove(&self, interactive: bool) -> Result<(), Failure> {
            let mut item = self.access(interactive)?;
            item.deletes += 1;
            if item.protect_deletion {
                return Err(Failure::Denied);
            }
            item.bytes = None;
            Ok(())
        }
    }

    struct Profile(PathBuf);
    impl Profile {
        fn new() -> Self {
            let dir = std::env::temp_dir().join(format!("aura-keychain-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir(&dir).unwrap();
            Self(dir)
        }
        fn store(&self, entry: &Fake) -> Storage {
            Storage::with_entries(&self.0, entry.clone(), Fake::default())
        }
    }
    impl Drop for Profile {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn session() -> Session {
        Session::new("SID=fake".into(), 0, Some("brand".into()))
    }

    #[test]
    fn one_time_read_never_turns_cookie_renewal_into_repeated_permission_requests() {
        let dir = Profile::new();
        let entry = Fake::default();
        let mut api = Api::new(&dir.0);
        api.keychain = dir.store(&entry);
        assert!(api.keychain.sign_in(&session()));
        api.keychain = dir.store(&entry);
        entry.block(Some(Failure::Denied));
        assert!(api.keychain.load(false).is_none());
        // The user authorizes just one read. No more grants are available.
        entry.block(None);
        assert!(api.retry_keychain(true, api.epoch()));
        let login = api.account().unwrap();
        let attempts = entry.0.lock().unwrap().attempts;
        entry.block(Some(Failure::Denied));
        for i in 1..=144 {
            let header = format!("SID=rotated{i}; Domain=.youtube.com");
            api.keep(&login, [header.as_str()]);
            api.retry_keychain(false, api.epoch());
            assert_eq!(api.keychain.pending(), None);
            assert!(!api.keychain.can_retry(false));
        }
        {
            let item = entry.0.lock().unwrap();
            assert_eq!(
                item.interactive, 1,
                "only the explicit read may request permission"
            );
            assert_eq!(
                item.attempts, attempts,
                "rotations must not access the Keychain"
            );
        }
        assert!(dir.0.join(SESSION).is_file());
        assert_eq!(api.account().unwrap().cookie, "SID=rotated144");
        entry.block(None);
        assert_eq!(
            dir.store(&entry).load(false).unwrap().cookie,
            "SID=rotated144"
        );
    }

    #[test]
    fn locked_keychain_allows_rotation_and_channel_switch_using_the_cached_key() {
        let dir = Profile::new();
        let entry = Fake::default();
        let mut api = Api::new(&dir.0);
        api.keychain = dir.store(&entry);
        let login = session();
        assert!(api.sign_in(login.clone(), api.epoch()));
        let before = entry.read(false).unwrap().unwrap();
        entry.block(Some(Failure::Locked));
        api.keep(&login, ["SID=one; Domain=.youtube.com"]);
        api.keep(&login, ["SID=two; Domain=.youtube.com"]);
        assert_eq!(api.keychain.pending(), None);
        assert_eq!(api.account().unwrap().cookie, "SID=two");
        assert_eq!(entry.0.lock().unwrap().bytes.as_ref(), Some(&before));
        assert!(api.switch_channel(None, api.epoch()).is_ok());
        entry.block(None);
        api.retry_keychain(false, api.epoch());
        let restored = dir.store(&entry).load(false).unwrap();
        assert_eq!(restored.cookie, "SID=two");
        assert_eq!(restored.channel(), None);
        let item = entry.0.lock().unwrap();
        assert_eq!((item.writes, item.interactive), (1, 0));
    }

    #[test]
    fn locked_start_never_uses_legacy_files_and_cancel_waits_for_an_explicit_retry() {
        let dir = Profile::new();
        let entry = Fake::default();
        let key = Fake::default();
        let store = Storage::with_entries(&dir.0, key.clone(), entry.clone());
        std::fs::write(dir.0.join(FILE), serde_json::to_vec(&session()).unwrap()).unwrap();
        entry.block(Some(Failure::Locked));
        assert!(store.load(false).is_none());
        assert_eq!(store.pending(), Some(Pending::Read));
        assert!(store.can_retry(false));
        entry.block(Some(Failure::Cancelled));
        assert!(store.load(true).is_none());
        assert!(!store.can_retry(false));
        assert!(store.can_retry(true));
        assert!(dir.0.join(FILE).exists());
        entry.block(None);
        assert!(store.load(true).is_some());
        assert_eq!(store.pending(), None);
        assert!(!dir.0.join(FILE).exists());
        assert_eq!(key.0.lock().unwrap().writes, 1);
    }

    #[test]
    fn sign_out_survives_a_restart_and_retries_only_removal() {
        let dir = Profile::new();
        let entry = Fake::default();
        let store = dir.store(&entry);
        assert!(store.sign_in(&session()));
        entry.block(Some(Failure::Locked));
        assert!(store.begin_logout());
        store.delete(false);
        assert_eq!(store.pending(), Some(Pending::Delete));
        assert_eq!(
            std::fs::read_to_string(dir.0.join(MARKER)).unwrap(),
            SIGNED_OUT
        );
        std::fs::write(dir.0.join(FILE), serde_json::to_vec(&session()).unwrap()).unwrap();
        let restarted = dir.store(&entry);
        assert!(restarted.load(false).is_none());
        assert_eq!(restarted.pending(), Some(Pending::Delete));
        entry.block(None);
        restarted.delete(false);
        assert!(!dir.0.join(MARKER).exists());
        assert!(!dir.0.join(FILE).exists());
        assert!(entry.read(false).unwrap().is_none());
        assert_eq!(entry.0.lock().unwrap().deletes, 1);
    }

    #[test]
    fn interrupted_replacement_recovers_only_a_committed_new_login() {
        for saved in [true, false] {
            let dir = Profile::new();
            let entry = Fake::default();
            let store = dir.store(&entry);
            let first = session();
            let next = session();
            assert!(store.sign_in(&first));
            assert!(store.begin_logout());
            store.mark(next.cache_id()).unwrap();
            if saved {
                assert!(store.save(&next, false));
                store.mark(next.cache_id()).unwrap();
            }
            let restored = dir.store(&entry).load(false);
            assert_eq!(
                restored.as_ref().map(Session::cache_id),
                saved.then(|| next.cache_id())
            );
            assert!(!dir.0.join(MARKER).exists());
            assert_eq!(entry.0.lock().unwrap().bytes.is_some(), saved);
        }
    }

    #[test]
    fn stale_logout_and_previous_login_cannot_affect_a_new_sign_in() {
        let dir = Profile::new();
        let entry = Fake::default();
        let mut api = Api::new(&dir.0);
        api.keychain = dir.store(&entry);
        let old = session();
        assert!(api.sign_in(old.clone(), 0));
        api.sign_out();
        let revoked = api.epoch();
        let next = session();
        assert!(api.sign_in(next.clone(), revoked));
        assert!(!api.sign_out_of(&old));
        assert!(!api.sign_out_at(revoked));
        assert!(!api.sign_in(old.clone(), revoked));
        api.keep(&old, ["SID=late; Domain=.youtube.com"]);
        api.retry_keychain(false, revoked);
        let stored = dir.store(&entry).load(false).unwrap();
        assert_eq!(stored.cache_id(), next.cache_id());
        assert_eq!(stored.cookie, next.cookie);
    }

    #[test]
    fn corrupt_marker_fails_closed_before_reading_any_secret() {
        let dir = Profile::new();
        let entry = Fake::default();
        std::fs::write(dir.0.join(MARKER), b"broken").unwrap();
        let store = dir.store(&entry);
        assert!(store.load(false).is_none());
        assert_eq!(store.pending(), Some(Pending::Read));
        assert_eq!(entry.0.lock().unwrap().reads, 0);
    }

    #[test]
    fn failed_migration_does_not_remove_the_only_working_copy() {
        let dir = Profile::new();
        let entry = Fake::default();
        let store = dir.store(&entry);
        entry.0.lock().unwrap().discard_writes = true;
        std::fs::write(dir.0.join(FILE), serde_json::to_vec(&session()).unwrap()).unwrap();
        let active = store.load(false).unwrap();
        assert_eq!(store.pending(), Some(Pending::Write));
        assert!(dir.0.join(FILE).exists());
        entry.0.lock().unwrap().discard_writes = false;
        assert!(store.save(&active, false));
        assert!(!dir.0.join(FILE).exists());
        assert_eq!(
            dir.store(&entry).load(false).unwrap().cache_id(),
            active.cache_id()
        );
    }

    #[test]
    fn locked_launch_recovers_once_and_restores_the_original_channel() {
        let dir = Profile::new();
        let entry = Fake::default();
        let original = session();
        assert!(dir.store(&entry).sign_in(&original));
        let mut api = Api::new(&dir.0);
        api.keychain = dir.store(&entry);
        entry.block(Some(Failure::Locked));
        assert!(api.keychain.load(false).is_none());
        let before = api.epoch();
        entry.block(None);
        assert!(api.retry_keychain(false, before));
        assert!(!api.retry_keychain(false, before));
        let restored = api.account().unwrap();
        assert_eq!(restored.cache_id(), original.cache_id());
        assert_eq!(restored.channel(), original.channel());
        assert_eq!(entry.0.lock().unwrap().interactive, 0);
    }

    #[test]
    fn denied_deletion_survives_relaunch_and_never_resurrects_the_old_session() {
        let dir = Profile::new();
        let entry = Fake::default();
        let store = dir.store(&entry);
        assert!(store.sign_in(&session()));
        assert!(store.begin_logout());
        entry.block(Some(Failure::Denied));
        store.delete(true);
        assert!(!store.can_retry(false));
        assert_eq!(store.pending(), Some(Pending::Delete));
        entry.block(None);
        let reopened = dir.store(&entry);
        assert!(reopened.load(false).is_none());
        assert!(entry.read(false).unwrap().is_none());
        assert_eq!(entry.0.lock().unwrap().interactive, 1);
    }
    #[test]
    fn one_legacy_grant_migrates_even_if_cleanup_is_refused() {
        let dir = Profile::new();
        let key = Fake::default();
        let legacy = Fake::default();
        let original = session();
        legacy.0.lock().unwrap().bytes = Some(serde_json::to_vec(&original).unwrap());
        legacy.0.lock().unwrap().protect_deletion = true;
        let open = || Storage::with_entries(&dir.0, key.clone(), legacy.clone());
        let store = open();
        legacy.block(Some(Failure::Denied));
        assert!(store.load(false).is_none());
        legacy.block(None);
        let mut active = store.load(true).unwrap();
        assert_eq!(store.pending(), None);
        assert_eq!(legacy.0.lock().unwrap().interactive, 1);
        assert_eq!(key.0.lock().unwrap().interactive, 0);
        let attempts = legacy.0.lock().unwrap().attempts;
        active.cookie = "SID=new".to_string();
        assert!(store.save(&active, false));
        drop(store);
        let reads = key.0.lock().unwrap().reads;
        let restored = open().load(false).unwrap();
        assert_eq!(restored.cookie, active.cookie);
        assert_eq!(restored.cache_id(), original.cache_id());
        assert_eq!(key.0.lock().unwrap().reads, reads + 1);
        std::fs::remove_file(dir.0.join(SESSION)).unwrap();
        assert!(open().load(false).is_none());
        assert_eq!(legacy.0.lock().unwrap().attempts, attempts);
    }

    #[test]
    fn encrypted_writes_are_private_and_use_independent_nonces() {
        use std::os::unix::fs::PermissionsExt;
        let dir = Profile::new();
        let entry = Fake::default();
        let store = dir.store(&entry);
        let login = session();
        assert!(store.sign_in(&login));
        let path = dir.0.join(SESSION);
        let first = std::fs::read(&path).unwrap();
        assert!(store.save(&login, false));
        let second = std::fs::read(&path).unwrap();
        assert_ne!(first, second);
        assert!(
            !second
                .windows(login.cookie.len())
                .any(|s| s == login.cookie.as_bytes())
        );
        assert_eq!(
            std::fs::metadata(path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(entry.0.lock().unwrap().bytes.as_ref().unwrap().len(), 32);
        assert!(!dir.0.join(FILE).exists());
        assert_eq!(std::fs::read_dir(&dir.0).unwrap().count(), 2);
    }

    #[test]
    fn damaged_file_or_lost_key_never_overwrites_or_restores_a_stale_login() {
        let dir = Profile::new();
        let key = Fake::default();
        assert!(dir.store(&key).sign_in(&session()));
        let path = dir.0.join(SESSION);
        let blob = std::fs::read(&path).unwrap();
        let legacy = Fake::default();
        legacy.0.lock().unwrap().bytes = Some(serde_json::to_vec(&session()).unwrap());
        let check = |bytes: &[u8]| {
            std::fs::write(&path, bytes).unwrap();
            let store = Storage::with_entries(&dir.0, key.clone(), legacy.clone());
            assert!(store.load(false).is_none());
            assert_eq!(store.pending(), Some(Pending::Read));
            assert_eq!(legacy.0.lock().unwrap().attempts, 0);
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
            assert_eq!(key.0.lock().unwrap().writes, 1);
        };
        check(&blob[..12]);
        for i in [0, 26, blob.len() - 1] {
            let mut damaged = blob.clone();
            damaged[i] ^= 1;
            check(&damaged);
        }
        for bytes in [None, Some(vec![0; 31]), Some(vec![1; 32])] {
            key.0.lock().unwrap().bytes = bytes;
            check(&blob);
        }
    }

    #[test]
    #[ignore = "uses a disposable macOS Keychain entry, never a real account"]
    fn native_keychain_round_trip() {
        let dir = Profile::new();
        let entry = || mac_session::Entry::session_key(&dir.0);
        let open = || Storage::with_entries(&dir.0, entry(), Fake::default());
        let mut login = session();
        let store = open();
        assert!(store.sign_in(&login));
        login.cookie = "SID=fixture-rotated".into();
        assert!(store.save(&login, false));
        drop(store);
        let restarted = open();
        let restored = restarted.load(false);
        assert!(restarted.begin_logout());
        restarted.delete(false);
        assert_eq!(restarted.pending(), None);
        assert!(entry().read(false).unwrap().is_none());
        assert!(!dir.0.join(SESSION).exists());
        assert_eq!(restored.unwrap().cookie, login.cookie);
    }
}
