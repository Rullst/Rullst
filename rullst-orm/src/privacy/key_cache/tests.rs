#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use aes_gcm::aead::{Aead, Generate, Nonce};

const KEY: &str = "0123456789abcdef0123456789abcdef";
const OTHER: &str = "abcdef0123456789abcdef0123456789";

fn schedules() -> usize {
    SCHEDULES.with(std::cell::Cell::get)
}

fn cached_ciphers() -> usize {
    CIPHERS.with(|ciphers| ciphers.borrow().len())
}

/// Whether `cipher` was built from `key`: it decrypts what `key` encrypted.
fn uses_key(cipher: &Aes256Gcm, key: &str) -> bool {
    let reference = Aes256Gcm::new_from_slice(key.as_bytes()).unwrap();
    let nonce = Nonce::<Aes256Gcm>::try_generate().unwrap();
    let ciphertext = reference.encrypt(&nonce, b"probe".as_slice()).unwrap();
    cipher.decrypt(&nonce, ciphertext.as_slice()).is_ok()
}

#[test]
fn a_key_value_is_decoded_once_per_thread_and_a_new_value_again() {
    let before = schedules();
    let first = cipher(KEY).unwrap();
    let again = cipher(KEY).unwrap();
    assert!(
        Rc::ptr_eq(&first, &again),
        "the same value reuses its cipher"
    );
    assert_eq!(schedules(), before + 1);
    assert!(uses_key(&first, KEY));

    let other = cipher(OTHER).unwrap();
    assert_eq!(schedules(), before + 2);
    assert!(uses_key(&other, OTHER) && !uses_key(&other, KEY));
    // The same key in another encoding is another setting value.
    let hex: String = KEY.bytes().map(|byte| format!("{byte:02x}")).collect();
    let encoded = cipher(&format!("hex:{hex}")).unwrap();
    assert_eq!(schedules(), before + 3);
    assert!(uses_key(&encoded, KEY));
}

#[test]
fn invalid_key_values_fail_every_time_and_are_not_cached() {
    let before = cached_ciphers();
    for _ in 0..2 {
        assert_eq!(cipher("short").unwrap_err(), PrivacyError::InvalidKeyLength);
        assert_eq!(
            cipher("hex:zz").unwrap_err(),
            PrivacyError::InvalidKeyEncoding("hex")
        );
    }
    assert_eq!(cached_ciphers(), before);
}

#[test]
fn the_cipher_cache_is_bounded_and_keeps_the_newest() {
    let keys: Vec<String> = (0..=MAX_CIPHERS)
        .map(|index| format!("{index:032}"))
        .collect();
    for key in &keys {
        cipher(key).unwrap();
    }
    assert_eq!(cached_ciphers(), MAX_CIPHERS);
    let before = schedules();
    cipher(&keys[MAX_CIPHERS]).unwrap();
    cipher(&keys[1]).unwrap();
    assert_eq!(schedules(), before, "the newest keys stay cached");
    cipher(&keys[0]).unwrap();
    assert_eq!(schedules(), before + 1, "the oldest key was dropped");
}

#[test]
fn the_keyring_is_parsed_once_per_value() {
    let ring = format!(r#"{{"a":"{KEY}"}}"#);
    let first = keyring(&ring).unwrap();
    assert!(Rc::ptr_eq(&first, &keyring(&ring).unwrap()));
    assert_eq!(first.get("a").and_then(|value| value.as_str()), Some(KEY));

    let changed = keyring(&format!(r#"{{"b":"{OTHER}"}}"#)).unwrap();
    assert!(changed.get("a").is_none());
    assert_eq!(
        changed.get("b").and_then(|value| value.as_str()),
        Some(OTHER)
    );
    assert!(matches!(
        keyring("not-json"),
        Err(PrivacyError::EnvError(_))
    ));
    // A failed parse leaves the last good value cached.
    let current = keyring(&format!(r#"{{"b":"{OTHER}"}}"#)).unwrap();
    assert!(Rc::ptr_eq(&changed, &current));
}

#[test]
fn a_dropped_cipher_wipes_its_key_schedule() {
    // Compiles only with aes-gcm's `zeroize` feature.
    fn wiped_on_drop<T: zeroize::ZeroizeOnDrop>() {}
    wiped_on_drop::<Aes256Gcm>();
}
