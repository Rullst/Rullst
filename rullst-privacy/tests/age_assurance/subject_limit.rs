//! The opt-in bound on the unexpired claims of one subject.

use super::*;

pub(super) fn two_per_subject() -> SubjectLimit {
    SubjectLimit::new(2, [7; 32]).unwrap()
}

fn account(subject: &str, tenant: &str, session: &str) -> SubjectBinding {
    SubjectBinding::new(subject, tenant, session, "academy", "enroll").unwrap()
}

/// `store` holds four claims, two per subject, and is empty at 1000.
pub(super) async fn one_subject_cannot_fill_the_store(store: &impl ReplayStore) {
    let first = account("user-1", "school-1", "session-1");
    let again = account("user-1", "school-1", "session-2");
    let claim = async |binding: &SubjectBinding, nonce: u8, now: i64| {
        store.claim_for(binding, [nonce; 32], now + 100, now).await
    };
    assert_eq!(claim(&first, 1, 1000).await, Ok(true));
    assert_eq!(claim(&again, 2, 1001).await, Ok(true));
    // A new session has no new allowance; a replay is still told apart.
    assert_eq!(claim(&again, 3, 1001).await, Err(AgeError::SubjectCapacity));
    assert_eq!(claim(&first, 1, 1001).await, Ok(false));
    // Another subject, and the same id in another tenant, are unaffected.
    assert_eq!(
        claim(&account("user-2", "school-1", "session-3"), 4, 1001).await,
        Ok(true)
    );
    assert_eq!(
        claim(&account("user-1", "school-2", "session-4"), 5, 1001).await,
        Ok(true)
    );
    // The store's own limit still applies.
    assert_eq!(
        claim(&account("user-3", "school-1", "session-5"), 6, 1001).await,
        Err(AgeError::StoreCapacity)
    );
    // A refused claim consumed nothing; an expired one makes room.
    assert_eq!(claim(&first, 3, 1100).await, Ok(true));
    assert_eq!(claim(&first, 7, 1100).await, Err(AgeError::SubjectCapacity));
    // A claim without a subject counts for none.
    assert_eq!(store.claim([8; 32], 1250, 1200).await, Ok(true));
    assert_eq!(claim(&first, 9, 1201).await, Ok(true));
}

#[tokio::test]
async fn the_local_store_bounds_each_subject() {
    let store = MemoryReplayStore::new(4)
        .unwrap()
        .with_subject_limit(two_per_subject());
    // Through a shared handle, as an application holds it.
    one_subject_cannot_fill_the_store(&Arc::new(store)).await;
}

#[tokio::test]
async fn without_the_option_one_subject_may_use_the_whole_store() {
    let store = MemoryReplayStore::new(4).unwrap();
    let subject = account("user-1", "school-1", "session-1");
    for nonce in 0..4 {
        assert_eq!(
            store.claim_for(&subject, [nonce; 32], 1100, 1000).await,
            Ok(true)
        );
    }
    assert_eq!(
        store.claim_for(&subject, [4; 32], 1100, 1000).await,
        Err(AgeError::StoreCapacity)
    );
}

/// Both callers of a store pass the subject: signed evidence and native
/// declarations.
#[tokio::test]
async fn assessments_count_for_the_subject_of_their_challenge() {
    let store = Arc::new(
        MemoryReplayStore::new(10)
            .unwrap()
            .with_subject_limit(SubjectLimit::new(1, [7; 32]).unwrap()),
    );
    let verifier = AgeVerifier::for_development(issuer(), store.clone());
    let clock = FixedClock(1001);
    let signed = challenge(AgeMethod::VerifiedAttribute);
    assert!(assess(&verifier, &signed, &clock).await.is_ok());
    assert_eq!(
        assess(&verifier, &challenge(AgeMethod::VerifiedAttribute), &clock).await,
        Err(AgeError::SubjectCapacity)
    );
    let policy = AgePolicy::new("native-declaration", RiskLevel::Low, 18).unwrap();
    let declared =
        AgeChallenge::issue(&policy, binding(), AgeMethod::SelfDeclaration, 1000).unwrap();
    assert_eq!(
        DeclarationGate::for_development(store)
            .assess_with_clock(
                &policy,
                &binding(),
                &declared,
                AgeDeclaration::Declined,
                &clock
            )
            .await,
        Err(AgeError::SubjectCapacity)
    );
}

/// `store` has a limit, but its schema was put back to version 1 meanwhile.
#[cfg(any(feature = "sqlite", feature = "postgres"))]
pub(super) async fn refuses_a_version_1_store(store: &impl ReplayStore) {
    // Later than every claim before.
    const NOW: i64 = 1_800_000_000;
    assert_eq!(
        store.claim_for(&binding(), [77; 32], NOW + 100, NOW).await,
        Err(AgeError::StoreConfiguration)
    );
}
