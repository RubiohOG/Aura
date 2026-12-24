//! Keep the per-profile encryption key separate from the legacy Google session.
//! Never interpret a refused operation as an absent item.
use std::path::Path;

use core_foundation::base::TCFType;
use security_framework::base::Error;
use security_framework::os::macos::keychain::{SecKeychain, SecPreferencesDomain};
use security_framework::os::macos::passwords::find_generic_password;
use security_framework_sys::base::{errSecAuthFailed, errSecItemNotFound};
use security_framework_sys::keychain_item::SecKeychainItemDelete;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Failure {
    Locked,
    Denied,
    Cancelled,
    Other,
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        match error.code() {
            -25308 | -25315 | -25291 => Self::Locked, // interaction not allowed/required, unavailable
            -128 => Self::Cancelled,
            code if code == errSecAuthFailed => Self::Denied,
            _ => Self::Other,
        }
    }
}

pub(crate) trait Credentials {
    fn read(&self, interactive: bool) -> Result<Option<Vec<u8>>, Failure>;
    fn create_key(&self, value: &[u8]) -> Result<(), Failure>;
    fn remove(&self, interactive: bool) -> Result<(), Failure>;
}

pub(crate) struct Entry {
    account: String,
}

impl Entry {
    pub(crate) fn session_key(dir: &Path) -> Self {
        Self {
            account: super::key("aura google session key v1", dir),
        }
    }

    pub(crate) fn new(dir: &Path) -> Self {
        Self {
            account: super::key("google session", dir),
        }
    }

    fn access<T>(
        &self,
        interactive: bool,
        action: impl FnOnce(&SecKeychain) -> Result<T, Failure>,
    ) -> Result<T, Failure> {
        #[cfg(debug_assertions)]
        if super::simulate_locked() {
            return Err(Failure::Locked);
        }
        // Serialize the interaction policy with every other operation in this vault.
        // The guard restores the previous state even when the lookup fails.
        let _lock = super::store::LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _silent = if !interactive && SecKeychain::user_interaction_allowed()? {
            Some(SecKeychain::disable_user_interaction()?)
        } else {
            None
        };
        let chain = SecKeychain::default_for_domain(SecPreferencesDomain::User)?;
        action(&chain)
    }
}

impl Credentials for Entry {
    fn read(&self, interactive: bool) -> Result<Option<Vec<u8>>, Failure> {
        self.access(interactive, |chain| {
            match find_generic_password(
                Some(std::slice::from_ref(chain)),
                super::SERVICE,
                &self.account,
            ) {
                Ok((data, _)) => Ok(Some(data.to_vec())),
                Err(e) if e.code() == errSecItemNotFound => Ok(None),
                Err(e) => Err(e.into()),
            }
        })
    }

    fn create_key(&self, value: &[u8]) -> Result<(), Failure> {
        self.access(false, |chain| {
            chain.add_generic_password(super::SERVICE, &self.account, value)?;
            Ok(())
        })
    }

    fn remove(&self, interactive: bool) -> Result<(), Failure> {
        self.access(interactive, |chain| {
            match find_generic_password(
                Some(std::slice::from_ref(chain)),
                super::SERVICE,
                &self.account,
            ) {
                Ok((_, item)) => {
                    // SAFETY: the retained item remains live through the call. The safe
                    // delete wrapper drops OSStatus, which we need to confirm removal.
                    let status = unsafe { SecKeychainItemDelete(item.as_concrete_TypeRef()) };
                    if status != 0 && status != errSecItemNotFound {
                        return Err(Error::from_code(status).into());
                    }
                    Ok(())
                }
                Err(e) if e.code() == errSecItemNotFound => Ok(()),
                Err(e) => Err(e.into()),
            }
        })
    }
}

pub(crate) fn previous_file(dir: &Path) -> Result<Option<Vec<u8>>, Failure> {
    super::file::get(&Entry::new(dir).account, dir).map_err(|_| Failure::Other)
}

pub(crate) fn remove_previous_file(dir: &Path) -> Result<(), Failure> {
    super::file::delete(&Entry::new(dir).account, dir).map_err(|_| Failure::Other)
}

#[cfg(test)]
#[test]
fn background_keychain_access_disables_dialogs_even_when_the_operation_fails() {
    // Check the actual Security framework policy without reading a Keychain item.
    let entry = Entry {
        account: "test".into(),
    };
    let policy = || {
        entry
            .access(true, |_| Ok(SecKeychain::user_interaction_allowed()?))
            .unwrap()
    };
    let initial = policy();
    let result: Result<(), Failure> = entry.access(false, |_| {
        assert!(!SecKeychain::user_interaction_allowed().unwrap());
        Err(Failure::Denied)
    });
    assert_eq!(result, Err(Failure::Denied));
    assert_eq!(policy(), initial);
}

// The signed app must perform the checks itself: a separate executable would
// have its own identity. The caller can neither select real keys nor set or
// receive arbitrary values. Only the two public fixture values are accepted.
pub(crate) fn rehearsal(request: &str) -> Result<(), Failure> {
    let (step, nonce) = request.split_once(':').ok_or(Failure::Other)?;
    let id = uuid::Uuid::parse_str(nonce).map_err(|_| Failure::Other)?;
    let entry = Entry {
        account: format!("aura-signing-test-{id}"),
    };
    const A: &[u8] = b"Aura fixture A";
    const B: &[u8] = b"Aura fixture B";
    let stored = entry.read(false)?;
    match (step, stored.as_deref()) {
        ("create", None) => entry.create_key(A)?,
        ("update", Some(A)) => entry.access(false, |chain| {
            let (_, mut item) = find_generic_password(
                Some(std::slice::from_ref(chain)),
                super::SERVICE,
                &entry.account,
            )?;
            item.set_password(B)?;
            Ok(())
        })?,
        ("verify", Some(B)) => return Ok(()),
        ("remove", Some(A | B)) => entry.remove(false)?,
        ("remove", None) => return Ok(()),
        _ => return Err(Failure::Other),
    }
    let expected = match step {
        "create" => Some(A),
        "update" => Some(B),
        _ => None,
    };
    (entry.read(false)?.as_deref() == expected)
        .then_some(())
        .ok_or(Failure::Other)
}
