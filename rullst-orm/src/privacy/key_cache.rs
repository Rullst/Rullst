//! Ciphers of the configured field-encryption keys and the parsed
//! `RULLST_ENCRYPTION_KEYRING`, cached per thread by the exact setting value.
//!
//! The settings are still looked up on every call; only the work that depends
//! on nothing but their value (decoding the key, the AES key schedule, the
//! keyring JSON) is reused, so a changed value is used on the next call.
//! Errors are not cached. The cache is per thread, so lookups share no lock.

use super::{PrivacyError, decode_configured_key, parse_keyring};
use aes_gcm::{Aes256Gcm, aead::KeyInit};
use std::cell::RefCell;
use std::rc::Rc;
use zeroize::Zeroizing;

/// The current key and the keyring's keys a thread keeps; past this the
/// oldest is dropped. More keyring keys than this still work, uncached.
const MAX_CIPHERS: usize = 16;

pub(super) type Keyring = serde_json::Map<String, serde_json::Value>;

thread_local! {
    static CIPHERS: RefCell<Vec<(Zeroizing<String>, Rc<Aes256Gcm>)>> =
        const { RefCell::new(Vec::new()) };
    static KEYRING: RefCell<Option<(Zeroizing<String>, Rc<Keyring>)>> =
        const { RefCell::new(None) };
}

#[cfg(test)]
thread_local! {
    static SCHEDULES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The cipher of a configured key value (raw, `base64:` or `hex:`).
pub(super) fn cipher(setting: &str) -> Result<Rc<Aes256Gcm>, PrivacyError> {
    let cached = CIPHERS
        .try_with(|ciphers| {
            let ciphers = ciphers.try_borrow().ok()?;
            ciphers
                .iter()
                .find(|(value, _)| value.as_str() == setting)
                .map(|(_, cipher)| Rc::clone(cipher))
        })
        .ok()
        .flatten();
    if let Some(cipher) = cached {
        return Ok(cipher);
    }
    let key = Zeroizing::new(decode_configured_key(setting)?);
    #[cfg(test)]
    SCHEDULES.with(|schedules| schedules.set(schedules.get() + 1));
    // `decode_configured_key` returns exactly 32 bytes.
    let cipher =
        Rc::new(Aes256Gcm::new_from_slice(&key).map_err(|_| PrivacyError::InvalidKeyLength)?);
    // Without the thread-local (thread teardown) the cipher goes uncached.
    let _ = CIPHERS.try_with(|ciphers| {
        if let Ok(mut ciphers) = ciphers.try_borrow_mut() {
            if ciphers.len() == MAX_CIPHERS {
                ciphers.remove(0);
            }
            ciphers.push((Zeroizing::new(setting.to_owned()), Rc::clone(&cipher)));
        }
    });
    Ok(cipher)
}

/// The parsed `RULLST_ENCRYPTION_KEYRING` value.
pub(super) fn keyring(setting: &str) -> Result<Rc<Keyring>, PrivacyError> {
    let cached = KEYRING
        .try_with(|keyring| {
            let keyring = keyring.try_borrow().ok()?;
            let (value, parsed) = keyring.as_ref()?;
            (value.as_str() == setting).then(|| Rc::clone(parsed))
        })
        .ok()
        .flatten();
    if let Some(keyring) = cached {
        return Ok(keyring);
    }
    let parsed = Rc::new(parse_keyring(setting)?);
    let _ = KEYRING.try_with(|keyring| {
        if let Ok(mut keyring) = keyring.try_borrow_mut() {
            *keyring = Some((Zeroizing::new(setting.to_owned()), Rc::clone(&parsed)));
        }
    });
    Ok(parsed)
}

#[cfg(test)]
mod tests;
