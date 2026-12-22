use super::*;

#[tokio::test]
async fn local_store_never_evicts_unexpired_claims_to_make_room() {
    let store = MemoryReplayStore::new(1).unwrap();
    assert!(store.claim([1; 32], 20, 10).await.unwrap());
    assert_eq!(
        store.claim([2; 32], 30, 10).await,
        Err(AgeError::StoreCapacity)
    );
    assert!(!store.claim([1; 32], 20, 10).await.unwrap());
    assert!(store.claim([2; 32], 30, 20).await.unwrap());
    assert!(MemoryReplayStore::new(0).is_err());
    assert!(MemoryReplayStore::new(100_001).is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_verifiers_consume_a_proof_once() {
    let store = Arc::new(MemoryReplayStore::new(10).unwrap());
    let challenge = Arc::new(challenge(AgeMethod::VerifiedAttribute));
    let (payload, signature) = signed(&challenge, AgeOutcome::MeetsThreshold);
    let barrier = Arc::new(tokio::sync::Barrier::new(8));
    let threads: Vec<_> = (0..8)
        .map(|_| {
            let verifier = AgeVerifier::for_development(issuer(), store.clone());
            let (challenge, payload, signature) =
                (challenge.clone(), payload.clone(), signature.clone());
            let barrier = barrier.clone();
            tokio::spawn(async move {
                barrier.wait().await;
                verifier
                    .verify_with_clock(
                        &policy(),
                        &binding(),
                        &challenge,
                        &payload,
                        &signature,
                        &FixedClock(1001),
                    )
                    .await
            })
        })
        .collect();
    let mut allowed = 0;
    for thread in threads {
        match thread.await.unwrap() {
            Ok(result) => {
                assert_eq!(result.decision(), AgeDecision::Allowed);
                allowed += 1;
            }
            Err(error) => assert_eq!(error, AgeError::Replay),
        }
    }
    assert_eq!(allowed, 1);
}

// A failure fixture, never evidence of a real shared durable backend.
struct UnavailableDurableStore;
impl ReplayStore for UnavailableDurableStore {
    fn durability(&self) -> ReplayDurability {
        ReplayDurability::SharedDurable
    }
    async fn claim(&self, _: [u8; 32], _: i64, _: i64) -> Result<bool, AgeError> {
        Err(AgeError::StoreUnavailable)
    }
}

#[tokio::test]
async fn production_denies_local_state_mocks_and_failed_durable_claims() {
    assert!(matches!(
        AgeVerifier::new(issuer(), MemoryReplayStore::new(1).unwrap()),
        Err(AgeError::DurableReplayRequired)
    ));
    let verifier = AgeVerifier::new(issuer(), UnavailableDurableStore).unwrap();
    let challenge = challenge(AgeMethod::VerifiedAttribute);
    let mock = MockAgeProvider::new("", AgeOutcome::MeetsThreshold).unwrap();
    assert_eq!(
        verifier
            .verify_mock_with_clock(&policy(), &binding(), &challenge, &mock, &FixedClock(1001))
            .await,
        Err(AgeError::MockInProduction)
    );
    let (payload, signature) = signed(&challenge, AgeOutcome::MeetsThreshold);
    assert_eq!(
        verifier
            .verify_with_clock(
                &policy(),
                &binding(),
                &challenge,
                &payload,
                &signature,
                &FixedClock(1001)
            )
            .await,
        Err(AgeError::StoreUnavailable)
    );
}

#[tokio::test]
async fn mocks_are_explicit_and_debug_output_omits_subject_references() {
    assert!(MockAgeProvider::new("live-credential", AgeOutcome::MeetsThreshold).is_err());
    for credentials in ["", "mock_local"] {
        let mock = MockAgeProvider::new(credentials, AgeOutcome::MeetsThreshold).unwrap();
        let challenge = challenge(AgeMethod::VerifiedAttribute);
        let result = verifier()
            .verify_mock_with_clock(&policy(), &binding(), &challenge, &mock, &FixedClock(1001))
            .await
            .unwrap();
        assert_eq!(result.assurance(), Assurance::OfflineMock);
        for debug in [
            format!("{:?}", binding()),
            format!("{challenge:?}"),
            format!("{result:?}"),
        ] {
            assert!(!debug.contains("subject-opaque"));
            assert!(!debug.contains("session-ref"));
        }
    }
}

#[tokio::test]
async fn claim_windows_are_inclusive_at_the_epoch_and_900_seconds() {
    for (expires, now) in [(1, 0), (900, 0), (1900, 1000)] {
        let store = MemoryReplayStore::new(1).unwrap();
        assert_eq!(store.claim([4; 32], expires, now).await, Ok(true));
    }
    let store = MemoryReplayStore::new(1).unwrap();
    assert_eq!(
        store.claim([4; 32], 901, 0).await,
        Err(AgeError::InvalidChallenge)
    );
}

/// A clock in milliseconds must not become the high-water mark that refuses
/// every correct time after it.
pub(super) async fn refuses_times_that_are_not_unix_seconds(store: &impl ReplayStore) {
    const LAST: i64 = 253_402_300_799;
    for now in [1_700_000_000_000, LAST + 1, i64::MAX - 1000, -1] {
        assert_eq!(
            store.claim([1; 32], now + 100, now).await,
            Err(AgeError::InvalidChallenge),
            "{now}"
        );
    }
    let now = 1_700_000_000;
    assert_eq!(store.claim([1; 32], now + 100, now).await, Ok(true));
    // The bound itself is a time a store accepts.
    assert_eq!(store.claim([2; 32], LAST + 1, LAST).await, Ok(true));
}

#[tokio::test]
async fn a_clock_in_milliseconds_does_not_stop_the_local_store() {
    refuses_times_that_are_not_unix_seconds(&MemoryReplayStore::new(4).unwrap()).await;
}

/// The README's repair statement that starts with `start`, for the time `now`.
#[cfg(any(feature = "sqlite", feature = "postgres"))]
pub(super) fn documented_repair(start: &str, now: i64) -> String {
    let readme = include_str!("../../README.md");
    let from = readme.find(start).expect("the README has the statement");
    let to = from + readme[from..].find(';').unwrap();
    readme[from..to].replace("<now>", &now.to_string())
}

/// `repair` runs the README's statement for the given time.
#[cfg(any(feature = "sqlite", feature = "postgres"))]
pub(super) async fn the_documented_repair_of_a_wrong_stored_time_works(
    store: &impl ReplayStore,
    repair: impl AsyncFnOnce(i64),
) {
    const WRONG: i64 = 5_000_000;
    // The longest challenge, claimed right before the clock jumps ahead: the
    // next claim deletes this one.
    assert_eq!(store.claim([1; 32], 1900, 1000).await, Ok(true));
    assert_eq!(store.claim([2; 32], WRONG + 900, WRONG).await, Ok(true));
    assert_eq!(
        store.claim([3; 32], 1950, 1050).await,
        Err(AgeError::ClockRollback)
    );

    repair(1900).await;
    // Whatever time a verifier reports now, the lost claim cannot be repeated.
    assert_eq!(
        store.claim([1; 32], 1900, 1900).await,
        Err(AgeError::InvalidChallenge)
    );
    assert_eq!(
        store.claim([1; 32], 1900, 1899).await,
        Err(AgeError::ClockRollback)
    );
    assert_eq!(store.claim([3; 32], 2000, 1900).await, Ok(true));
    assert_eq!(store.claim([3; 32], 2000, 1900).await, Ok(false));
    // The claim made at the wrong time still stands when that time comes.
    assert_eq!(store.claim([2; 32], WRONG + 900, WRONG).await, Ok(false));
}
