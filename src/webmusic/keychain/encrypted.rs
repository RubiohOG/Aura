//! One independent random key per profile. No passwords or cookies in this file's header.
//! A fresh nonce allows the session to rotate without updating the Keychain item.
use super::{Credentials, Failure};
use chacha20poly1305::{
    KeyInit, XChaCha20Poly1305, XNonce,
    aead::{Aead, Payload},
};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use zeroize::Zeroizing;

const HEADER: &[u8] = b"Aura.GoogleSession.v1\0";
const NONCE_LEN: usize = 24;
pub(super) struct Cipher(XChaCha20Poly1305);

impl Cipher {
    pub(super) fn open(
        entry: &dyn Credentials,
        interactive: bool,
        allow_creation: bool,
    ) -> Result<Self, Failure> {
        let key = match entry.read(interactive)? {
            Some(bytes) => Zeroizing::new(bytes),
            None if allow_creation => {
                let mut key = Zeroizing::new(vec![0; 32]);
                getrandom::fill(&mut key).map_err(|_| Failure::Other)?;
                // Add only. A concurrent creator must never have its key overwritten.
                entry.create_key(&key)?;
                let saved = Zeroizing::new(entry.read(false)?.ok_or(Failure::Other)?);
                if saved != key {
                    return Err(Failure::Other);
                }
                key
            }
            None => return Err(Failure::Other),
        };
        XChaCha20Poly1305::new_from_slice(&key)
            .map(Self)
            .map_err(|_| Failure::Other)
    }

    pub(super) fn seal(&self, plaintext: &[u8]) -> Result<Vec<u8>, Failure> {
        let mut nonce = [0; NONCE_LEN];
        getrandom::fill(&mut nonce).map_err(|_| Failure::Other)?;
        let ciphertext = self
            .0
            .encrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: plaintext,
                    aad: HEADER,
                },
            )
            .map_err(|_| Failure::Other)?;
        Ok([HEADER, &nonce, &ciphertext].concat())
    }

    pub(super) fn unseal(&self, blob: &[u8]) -> Result<Zeroizing<Vec<u8>>, Failure> {
        let (nonce, msg) = blob
            .strip_prefix(HEADER)
            .and_then(|b| b.split_at_checked(NONCE_LEN))
            .ok_or(Failure::Other)?;
        self.0
            .decrypt(XNonce::from_slice(nonce), Payload { msg, aad: HEADER })
            .map(Zeroizing::new)
            .map_err(|_| Failure::Other)
    }
}

/// Keep the old file intact until a complete, private replacement is ready.
pub(super) fn write(path: &Path, bytes: &[u8]) -> Result<(), Failure> {
    let dir = path.parent().ok_or(Failure::Other)?;
    let tmp = dir.join(format!(".google-session-{}.tmp", uuid::Uuid::new_v4()));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)
        .map_err(|_| Failure::Other)?;
    let result = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&tmp, path)?;
        std::fs::File::open(dir)?.sync_all()
    })();
    result.map_err(|_| {
        let _ = std::fs::remove_file(tmp);
        Failure::Other
    })
}
