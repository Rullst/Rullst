//! What the login jail writes to security telemetry.

use super::*;

#[test]
fn a_jail_does_not_put_the_login_identity_in_live_events() {
    let identity = format!("carol-{}@example.com", rand::random::<u64>());
    let guard = LoginGuard {
        max_failures: 1,
        ..LoginGuard::default()
    };
    assert_eq!(guard.record_login_failure(&identity), JAILED_DELAY);
    for event in SecurityStore::global().live_events() {
        assert!(
            !event.details.contains("carol-") && !event.client_ip.contains("carol-"),
            "live event holds the raw identity: {event:?}"
        );
    }
}

#[test]
fn the_jail_event_names_the_identity_by_a_digest_prefix() {
    // SHA-256("alice@example.com") starts with ff8d9819fc0e12bf.
    let event = jail_event("  alice@example.com ", Duration::from_secs(900), 5);
    assert_eq!(event.event_type, "LOGIN_JAIL_TRIGGERED");
    assert_eq!(
        event.details,
        "Identity sha256:ff8d9819fc0e placed in a 900s jail after 5 failed login attempts"
    );
    assert_eq!(event.client_ip, "unknown");
}

#[test]
fn an_address_identity_is_the_client_address_of_the_event() {
    let event = jail_event(" 192.0.2.7 ", Duration::from_secs(60), 3);
    assert_eq!(event.client_ip, "192.0.2.7");
    assert!(!event.details.contains("192.0.2.7"), "{}", event.details);
    assert!(
        event
            .details
            .ends_with("placed in a 60s jail after 3 failed login attempts")
    );

    // A value that is not an address never reaches the address field.
    let event = jail_event(
        "hunter2-typed-in-the-wrong-field",
        Duration::from_secs(60),
        3,
    );
    assert_eq!(event.client_ip, "unknown");
    assert!(!event.details.contains("hunter2"));
}

#[test]
fn a_jail_is_recorded_as_a_live_event() {
    let identity = format!("dave-{}@example.com", rand::random::<u64>());
    let digest = Sha256::digest(identity.as_bytes());
    let prefix: String = digest[..6].iter().map(|b| format!("{b:02x}")).collect();
    let guard = LoginGuard {
        max_failures: 1,
        ..LoginGuard::default()
    };

    assert_eq!(guard.record_login_failure(&identity), JAILED_DELAY);

    let recorded = SecurityStore::global()
        .live_events()
        .into_iter()
        .filter(|event| event.event_type == "LOGIN_JAIL_TRIGGERED")
        .filter(|event| event.details.contains(&format!("sha256:{prefix} ")))
        .count();
    assert_eq!(recorded, 1);
}
