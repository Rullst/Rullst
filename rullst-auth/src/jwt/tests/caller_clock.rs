//! The in-memory store answers `is_revoked` at the caller's `now` without
//! removing anything, and prunes only when it writes, by its own clock.
use super::*;

const THIRTY_DAYS: u64 = 30 * 24 * 60 * 60;

fn thirty_day_policy() -> ApplicationJwtPolicy {
    ApplicationJwtPolicy::development(
        "https://auth.example.test",
        "rullst-academy",
        Duration::from_secs(THIRTY_DAYS),
        signing_key("2026-08-a", FIRST_SECRET),
    )
    .expect("development policy")
}

/// A 30-day token of `learner-9` with four minutes of life left.
fn nearly_expired(policy: &ApplicationJwtPolicy) -> (String, ApplicationJwtClaims) {
    let now = unix_time().expect("clock");
    let token = policy
        .issue_at(
            "learner-9".to_string(),
            Vec::<String>::new(),
            1,
            Duration::from_secs(THIRTY_DAYS),
            now - THIRTY_DAYS + 240,
        )
        .expect("token");
    let claims = policy.decode_and_validate(&token, now).expect("live token");
    (token, claims)
}

#[test]
fn a_later_caller_clock_removes_no_widened_cutoff() {
    let policy = thirty_day_policy();
    let (token, claims) = nearly_expired(&policy);
    // A store of one always widens to a subject cutoff.
    let store = InMemoryJwtRevocationStore::new(1).expect("bounded store");
    store.revoke_token(&claims).expect("widened revocation");
    assert_eq!(policy.verify(&token, &store), Err(JwtError::Revoked));
    // Past the prune bound of the cutoff, at the caller's clock only.
    let later = unix_time().expect("clock") + 600;
    assert!(store.is_revoked(&claims, later).unwrap());
    assert_eq!(store.entry_count().unwrap(), 1);
    assert_eq!(policy.verify(&token, &store), Err(JwtError::Revoked));
}

#[test]
fn a_later_caller_clock_removes_no_token_entry() {
    let policy = thirty_day_policy();
    let (token, claims) = nearly_expired(&policy);
    let store = InMemoryJwtRevocationStore::new(16).expect("bounded store");
    store.revoke_token(&claims).expect("token revocation");
    // The entry has expired at that `now`, so it answers `false` there, and
    // stays for the real clock.
    assert!(!store.is_revoked(&claims, claims.exp).unwrap());
    assert!(store.is_revoked(&claims, claims.exp - 1).unwrap());
    assert_eq!(store.entry_count().unwrap(), 1);
    assert_eq!(policy.verify(&token, &store), Err(JwtError::Revoked));
}

#[test]
fn a_version_one_subject_entry_without_a_cutoff_is_pruned_on_write() {
    let policy = development_policy();
    let store = InMemoryJwtRevocationStore::new(16).expect("bounded store");
    store
        .revoke_subject_before("learner-1", 1)
        .expect("subject entry");
    assert_eq!(store.entry_count().unwrap(), 1);
    // The next write drops the entry that rejects nothing, and keeps one
    // that raised the session version.
    store
        .revoke_subject_before("learner-2", 2)
        .expect("subject entry");
    assert_eq!(store.entry_count().unwrap(), 1);
    let now = unix_time().expect("clock");
    let (_, claims) = verified(&policy, "learner-3", now - 1);
    store.revoke_token(&claims).expect("token revocation");
    assert_eq!(store.entry_count().unwrap(), 2);
    let (version_one, _) = verified(&policy, "learner-2", now - 1);
    assert_eq!(policy.verify(&version_one, &store), Err(JwtError::Revoked));
}
