#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::*;
use crate::BrokerConfig;

const PRIMARY: &str = "rullst.messaging.encrypted.v1:storage";

fn namespace() -> Namespace {
    Namespace::try_new("storage-profile").unwrap()
}

fn binding(namespace: &Namespace) -> MessageBinding<'_> {
    MessageBinding::message(
        namespace,
        "events",
        1,
        "msg_0123456789abcdef0123456789abcdef",
        "ready",
        "application/json",
        1_800_000_000_000,
    )
}

fn encrypted() -> StorageProfile {
    let keyring = MessagingKeyring::new(MessagingStorageKey::try_new("storage", [71; 32]).unwrap())
        .with_decryption_key(MessagingStorageKey::try_new("other", [72; 32]).unwrap())
        .unwrap();
    StorageProfile::encrypted(keyring)
}

#[test]
fn plaintext_profiles_accept_only_an_empty_probe() {
    let plaintext = StorageProfile::plaintext();
    assert_eq!(plaintext.open_probe(&namespace(), &[]), Ok(String::new()));
    assert_eq!(
        plaintext.open_probe(&namespace(), &[0]),
        Err(MessagingError::ConfigurationConflict)
    );
}

#[test]
fn markers_name_the_primary_key_and_require_a_known_key() {
    let profile = encrypted();
    assert!(profile.is_primary_marker(PRIMARY));
    assert!(!profile.is_primary_marker("rullst.messaging.encrypted.v1:other"));
    assert_eq!(profile.ensure_key_available(PRIMARY), Ok(()));
    assert_eq!(
        profile.ensure_key_available("rullst.messaging.encrypted.v1:missing"),
        Err(MessagingError::StorageKeyUnavailable)
    );
    assert_eq!(
        StorageProfile::plaintext().ensure_key_available(PRIMARY),
        Err(MessagingError::ConfigurationConflict)
    );
}

#[test]
fn decoding_needs_the_marker_of_the_sealing_key() {
    let profile = encrypted();
    let namespace = namespace();
    let (marker, sealed) = profile
        .encode_message(binding(&namespace), &MessageHeaders::new(), &[7; 16])
        .unwrap();
    assert_eq!(marker, PRIMARY);
    let (_, payload) = profile
        .decode_message(binding(&namespace), marker, sealed.clone(), 16)
        .unwrap();
    assert_eq!(payload, vec![7; 16]);
    assert_eq!(
        profile
            .decode_message(
                binding(&namespace),
                "rullst.messaging.encrypted.v1:other".to_owned(),
                sealed,
                16,
            )
            .err(),
        Some(MessagingError::StorageAuthenticationFailed)
    );
}

#[test]
fn a_four_byte_plaintext_is_read_as_empty_headers() {
    let profile = encrypted();
    let StorageProfile::Encrypted(keyring) = &profile else {
        panic!("encrypted profile");
    };
    let namespace = namespace();
    let sealed = seal(keyring.primary(), binding(&namespace), &[0; 4]).unwrap();
    assert_eq!(
        profile
            .decode_message(binding(&namespace), PRIMARY.to_owned(), sealed, 16)
            .err(),
        Some(MessagingError::CorruptStorage {
            context: "message header encoding"
        })
    );
}

/// Headers whose JSON is as long as validation allows: 32 one-byte names and
/// 8,160 value bytes, all of them `"`, which JSON escapes.
fn longest_headers() -> MessageHeaders {
    let mut headers = MessageHeaders::new();
    let names = "abcdefghijklmnopqrstuvwxyz012345";
    // 32 one-byte names and 32 values of 255 bytes fill the 8,192 bytes.
    for name in names.chars() {
        headers
            .try_insert(name.to_string(), "\"".repeat(255))
            .unwrap();
    }
    assert_eq!(
        headers.try_insert("z9", "x"),
        Err(MessagingError::CapacityExceeded {
            resource: "message headers",
            limit: 32,
        })
    );
    headers
}

#[test]
fn an_encrypted_record_adds_at_most_the_documented_overhead() {
    let headers = longest_headers();
    assert_eq!(serde_json::to_vec(&headers).unwrap().len(), 16_545);
    assert_eq!(MAX_HEADER_JSON_BYTES, 16_545);
    assert_eq!(ENCRYPTED_RECORD_BYTES, 16_586);
    let namespace = namespace();
    let payload = vec![7; 1_000];
    let (_, sealed) = encrypted()
        .encode_message(binding(&namespace), &headers, &payload)
        .unwrap();
    assert_eq!(sealed.len(), 1_000 + 16_586 + "storage".len());
}

#[test]
fn an_encrypted_profile_needs_a_retained_ceiling_that_holds_one_record() {
    let base = BrokerConfig::try_new("ceiling")
        .unwrap()
        .with_limits(10, 2, 3, 1_000)
        .unwrap();
    let exact = 1_000 + 16_586 + "storage".len();
    let fits = base.clone().with_retained_byte_limit(exact).unwrap();
    let short = base.clone().with_retained_byte_limit(exact - 1).unwrap();
    let profile = encrypted();
    assert_eq!(profile.check_retained_limit(&fits), Ok(()));
    assert_eq!(
        profile.check_retained_limit(&short),
        Err(MessagingError::Invalid {
            field: "retained byte limit",
            reason: "must hold one encrypted record of the payload byte limit",
        })
    );
    assert_eq!(profile.check_retained_limit(&base), Ok(()));
    let plaintext = base.with_retained_byte_limit(1_000).unwrap();
    assert_eq!(
        StorageProfile::plaintext().check_retained_limit(&plaintext),
        Ok(())
    );
}
