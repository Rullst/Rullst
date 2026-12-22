//! Pre-v12 ciphertext: base64 of the nonce and the AES-GCM output, with no
//! envelope, key ID or authenticated context.

use super::{
    DEFAULT_KEY_ID, KEYRING_ENV, NONCE_LENGTH, PrivacyError, TAG_LENGTH, current_cipher, key_cache,
    settings,
};
use aes_gcm::{
    Aes256Gcm,
    aead::{Aead, KeyInit, Nonce},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};

/// Decrypts a pre-v12 value, which names no key: the current key first, then
/// the `RULLST_ENCRYPTION_KEYRING` keys (`default`, the implicit ID of those
/// values, before the others), so legacy rows stay readable after rotation.
/// AES-GCM authentication rejects every key but the one that wrote the value.
pub(super) fn decrypt_legacy_configured(encrypted: &str) -> Result<String, PrivacyError> {
    let rejected = match decrypt_legacy_with(encrypted, &*current_cipher()?) {
        Err(error @ PrivacyError::DecryptionFailed(_)) => error,
        other => return other,
    };
    let Some(keyring) = settings::setting(KEYRING_ENV)? else {
        return Err(rejected);
    };
    let values = key_cache::keyring(&keyring)?;
    let candidates = values.get(DEFAULT_KEY_ID).into_iter().chain(
        values
            .iter()
            .filter(|(key_id, _)| key_id.as_str() != DEFAULT_KEY_ID)
            .map(|(_, key)| key),
    );
    for candidate in candidates {
        let key = candidate.as_str().ok_or_else(|| {
            PrivacyError::EnvError(format!("{KEYRING_ENV} values must be key strings"))
        })?;
        match decrypt_legacy_with(encrypted, &*key_cache::cipher(key)?) {
            Err(PrivacyError::DecryptionFailed(_)) => continue,
            other => return other,
        }
    }
    Err(rejected)
}

pub(super) fn decrypt_legacy_aes_gcm(encrypted: &str, key: &[u8]) -> Result<String, PrivacyError> {
    let payload = legacy_payload(encrypted)?;
    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|error| PrivacyError::DecryptionFailed(error.to_string()))?;
    decrypt_legacy_payload(&payload, &cipher)
}

fn decrypt_legacy_with(encrypted: &str, cipher: &Aes256Gcm) -> Result<String, PrivacyError> {
    decrypt_legacy_payload(&legacy_payload(encrypted)?, cipher)
}

fn legacy_payload(encrypted: &str) -> Result<Vec<u8>, PrivacyError> {
    // v12 reads the pre-v12 nonce+ciphertext base64 representation so existing
    // `SecretString` rows can be loaded and rewritten into the versioned format.
    let payload = STANDARD
        .decode(encrypted)
        .map_err(|error| PrivacyError::Base64Error(error.to_string()))?;
    if payload.len() < NONCE_LENGTH + TAG_LENGTH {
        return Err(PrivacyError::PayloadTooShort);
    }
    Ok(payload)
}

fn decrypt_legacy_payload(payload: &[u8], cipher: &Aes256Gcm) -> Result<String, PrivacyError> {
    let nonce = Nonce::<Aes256Gcm>::try_from(&payload[..NONCE_LENGTH])
        .map_err(|error| PrivacyError::DecryptionFailed(error.to_string()))?;
    let ciphertext = &payload[NONCE_LENGTH..];

    let plaintext = cipher
        .decrypt(&nonce, ciphertext)
        .map_err(|error| PrivacyError::DecryptionFailed(error.to_string()))?;

    String::from_utf8(plaintext).map_err(|error| PrivacyError::Utf8Error(error.to_string()))
}
