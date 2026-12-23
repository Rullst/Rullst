#![allow(clippy::unwrap_used, clippy::expect_used)]
//! A power loss between the durable counter commit and the bootloader switch
//! (13.1): the committed update, and only it, can be finished.

use ed25519_dalek::{Signer, SigningKey};
use rullst_iot::{
    BootPartition, OtaError, OtaManager, OtaManifest, OtaStatus, RollbackCounterError,
    RollbackCounterStore,
};
use sha2::{Digest, Sha256};

const IMAGE: &[u8] = b"firmware image in the inactive bank";

/// Records the committed manifest with the counter, unless `counter_only`.
#[derive(Default)]
struct Store {
    counter: u64,
    manifest: Option<[u8; 32]>,
    counter_only: bool,
    transitions: usize,
    load_error: Option<RollbackCounterError>,
    manifest_error: Option<RollbackCounterError>,
    /// The next transition fails without a change.
    commit_error: Option<RollbackCounterError>,
    /// The next transition succeeds but reports a failure.
    lose_acknowledgement: bool,
}

impl RollbackCounterStore for Store {
    fn load(&mut self) -> Result<u64, RollbackCounterError> {
        self.load_error.take().map_or(Ok(self.counter), Err)
    }

    fn compare_and_set(
        &mut self,
        expected: u64,
        proposed: u64,
    ) -> Result<(), RollbackCounterError> {
        if self.counter != expected {
            return Err(RollbackCounterError::Conflict {
                expected,
                actual: self.counter,
            });
        }
        if proposed <= self.counter {
            return Err(RollbackCounterError::NonMonotonic {
                current: self.counter,
                proposed,
            });
        }
        self.counter = proposed;
        self.manifest = None;
        self.transitions += 1;
        Ok(())
    }

    fn compare_and_set_with_manifest(
        &mut self,
        expected: u64,
        proposed: u64,
        manifest_sha256: &[u8; 32],
    ) -> Result<(), RollbackCounterError> {
        if let Some(error) = self.commit_error.take() {
            return Err(error);
        }
        self.compare_and_set(expected, proposed)?;
        if !self.counter_only {
            self.manifest = Some(*manifest_sha256);
        }
        if std::mem::take(&mut self.lose_acknowledgement) {
            return Err(RollbackCounterError::Unavailable);
        }
        Ok(())
    }

    fn load_committed_manifest(&mut self) -> Result<Option<[u8; 32]>, RollbackCounterError> {
        self.manifest_error.take().map_or(Ok(self.manifest), Err)
    }
}

/// Implements only the two methods required since 13.0.
struct CounterOnly(u64);

impl RollbackCounterStore for CounterOnly {
    fn load(&mut self) -> Result<u64, RollbackCounterError> {
        Ok(self.0)
    }

    fn compare_and_set(&mut self, _: u64, proposed: u64) -> Result<(), RollbackCounterError> {
        self.0 = proposed;
        Ok(())
    }
}

fn key() -> SigningKey {
    SigningKey::from_bytes(&[91_u8; 32])
}

/// A device that started from bank A.
fn boot(store: &mut impl RollbackCounterStore) -> OtaManager {
    OtaManager::new_with_running_partition(
        "resume-board",
        "12.0.0",
        BootPartition::PartitionA,
        key().verifying_key().to_bytes(),
        store,
    )
    .unwrap()
}

fn signed(target: &str, version: &str, counter: u64, image: &[u8]) -> (OtaManifest, Vec<u8>) {
    let manifest = OtaManifest::from_firmware(target, version, counter, image).unwrap();
    let signature = key().sign(&manifest.signing_bytes().unwrap());
    (manifest, signature.to_bytes().to_vec())
}

/// Commits `manifest`, then loses power before the bootloader switch.
fn commit_then_lose_power(
    store: &mut impl RollbackCounterStore,
    (manifest, signature): &(OtaManifest, Vec<u8>),
) {
    let mut manager = boot(store);
    manager.verify_update(manifest, IMAGE, signature).unwrap();
    manager.commit_verified_update_with_store(store).unwrap();
}

#[test]
fn an_update_committed_before_a_power_loss_is_finished_after_it() {
    let mut store = Store::default();
    let update = signed("resume-board", "12.1.0", 8, IMAGE);
    commit_then_lose_power(&mut store, &update);

    let mut manager = boot(&mut store);
    // The old firmware runs with the new counter: a plain update is a replay.
    assert_eq!(
        manager.verify_update(&update.0, IMAGE, &update.1),
        Err(OtaError::RollbackDetected {
            current: 8,
            proposed: 8
        })
    );
    let mut image = manager
        .resume_committed_update(&update.0, &update.1, &mut store)
        .unwrap();
    for chunk in IMAGE.chunks(7) {
        image.update(chunk).unwrap();
    }
    image.finish().unwrap();
    assert_eq!(manager.status(), OtaStatus::Verified);
    assert_eq!(
        manager.verified_target_partition(),
        Ok(BootPartition::PartitionB)
    );
    let receipt = manager
        .commit_verified_update_with_store(&mut store)
        .unwrap();
    assert_eq!(receipt.target_partition(), BootPartition::PartitionB);
    assert_eq!(receipt.version(), "12.1.0");
    assert_eq!(receipt.rollback_counter(), 8);
    assert_eq!((store.counter, store.transitions), (8, 1));
    assert_eq!(manager.firmware_version(), "12.1.0");

    // The manager then takes the next update as usual.
    let next = signed("resume-board", "12.2.0", 9, IMAGE);
    manager.verify_update(&next.0, IMAGE, &next.1).unwrap();
    manager
        .commit_verified_update_with_store(&mut store)
        .unwrap();
    assert_eq!((store.counter, store.transitions), (9, 2));
}

#[test]
fn a_resumed_image_is_hashed_again() {
    let mut store = Store::default();
    let update = signed("resume-board", "12.1.0", 8, IMAGE);
    commit_then_lose_power(&mut store, &update);
    let mut manager = boot(&mut store);
    let mut damaged = IMAGE.to_vec();
    damaged[3] ^= 1;
    let mut image = manager
        .resume_committed_update(&update.0, &update.1, &mut store)
        .unwrap();
    image.update(&damaged).unwrap();
    assert_eq!(image.finish(), Err(OtaError::FirmwareHashMismatch));
    assert_eq!(manager.status(), OtaStatus::Failed);
    assert_eq!(
        manager.commit_verified_update_with_store(&mut store),
        Err(OtaError::NoVerifiedUpdate)
    );
}

#[test]
fn only_the_exact_committed_manifest_is_resumed() {
    let mut store = Store::default();
    let update = signed("resume-board", "12.1.0", 8, IMAGE);
    commit_then_lose_power(&mut store, &update);
    let mut manager = boot(&mut store);
    let mut wrong_signature = update.1.clone();
    wrong_signature[0] ^= 1;
    for (label, (manifest, signature), expected) in [
        (
            "another image with the same counter",
            signed("resume-board", "12.1.0", 8, b"other image"),
            OtaError::NotTheCommittedUpdate,
        ),
        (
            "another version of the same image and counter",
            signed("resume-board", "12.1.1", 8, IMAGE),
            OtaError::NotTheCommittedUpdate,
        ),
        (
            "an older counter",
            signed("resume-board", "12.0.9", 7, IMAGE),
            OtaError::RollbackDetected {
                current: 8,
                proposed: 7,
            },
        ),
        (
            "a counter not committed yet",
            signed("resume-board", "12.2.0", 9, IMAGE),
            OtaError::NotTheCommittedUpdate,
        ),
        (
            "another target",
            signed("other-board", "12.1.0", 8, IMAGE),
            OtaError::TargetMismatch,
        ),
        (
            "a wrong signature",
            (update.0.clone(), wrong_signature),
            OtaError::SignatureInvalid,
        ),
    ] {
        let error = manager
            .resume_committed_update(&manifest, &signature, &mut store)
            .err();
        assert_eq!(error, Some(expected), "{label}");
        assert_eq!(manager.status(), OtaStatus::Failed, "{label}");
        assert!(manager.pending_manifest().is_none(), "{label}");
    }
    assert!(
        !OtaError::NotTheCommittedUpdate.to_string().is_empty(),
        "the error has a message"
    );
}

#[test]
fn a_store_that_records_no_manifest_resumes_nothing() {
    let update = signed("resume-board", "12.1.0", 8, IMAGE);
    let mut required_only = CounterOnly(7);
    commit_then_lose_power(&mut required_only, &update);
    assert_eq!(required_only.0, 8);
    assert_eq!(required_only.load_committed_manifest(), Ok(None));
    assert_eq!(
        boot(&mut required_only)
            .resume_committed_update(&update.0, &update.1, &mut required_only)
            .err(),
        Some(OtaError::NotTheCommittedUpdate)
    );
    let mut store = Store {
        counter_only: true,
        ..Store::default()
    };
    commit_then_lose_power(&mut store, &update);
    assert_eq!(
        boot(&mut store)
            .resume_committed_update(&update.0, &update.1, &mut store)
            .err(),
        Some(OtaError::NotTheCommittedUpdate)
    );
}

#[test]
fn a_store_failure_or_a_later_commit_stops_the_resumed_commit() {
    let mut store = Store::default();
    let update = signed("resume-board", "12.1.0", 8, IMAGE);
    commit_then_lose_power(&mut store, &update);
    let mut manager = boot(&mut store);
    for loading_manifest in [false, true] {
        let error = Some(RollbackCounterError::Unavailable);
        if loading_manifest {
            store.manifest_error = error;
        } else {
            store.load_error = error;
        }
        assert_eq!(
            manager
                .resume_committed_update(&update.0, &update.1, &mut store)
                .err(),
            Some(RollbackCounterError::Unavailable.into())
        );
    }
    let mut image = manager
        .resume_committed_update(&update.0, &update.1, &mut store)
        .unwrap();
    image.update(IMAGE).unwrap();
    image.finish().unwrap();
    // A transient failure keeps the verified update for another try.
    store.load_error = Some(RollbackCounterError::Unavailable);
    assert_eq!(
        manager.commit_verified_update_with_store(&mut store),
        Err(RollbackCounterError::Unavailable.into())
    );
    assert_eq!(manager.status(), OtaStatus::Verified);
    // Another writer committed a newer update meanwhile.
    store.compare_and_set(8, 9).unwrap();
    assert_eq!(
        manager.commit_verified_update_with_store(&mut store),
        Err(RollbackCounterError::Conflict {
            expected: 8,
            actual: 9
        }
        .into())
    );
    assert_eq!(manager.firmware_version(), "12.0.0");
    assert_eq!(
        manager
            .resume_committed_update(&update.0, &update.1, &mut store)
            .err(),
        Some(
            RollbackCounterError::Conflict {
                expected: 8,
                actual: 9
            }
            .into()
        )
    );
}

#[test]
fn a_digest_stored_without_its_counter_never_skips_the_transition() {
    // A store that is not atomic lost power between the digest and the
    // counter: the manifest of counter 9 is recorded while 8 is committed.
    let next = signed("resume-board", "12.2.0", 9, IMAGE);
    let mut store = Store {
        counter: 8,
        manifest: Some(Sha256::digest(next.0.signing_bytes().unwrap()).into()),
        ..Store::default()
    };
    let mut manager = boot(&mut store);
    assert_eq!(
        manager
            .resume_committed_update(&next.0, &next.1, &mut store)
            .err(),
        Some(OtaError::NotTheCommittedUpdate)
    );
    manager.verify_update(&next.0, IMAGE, &next.1).unwrap();
    manager
        .commit_verified_update_with_store(&mut store)
        .unwrap();
    assert_eq!((store.counter, store.transitions), (9, 1));
}

#[test]
fn a_retry_never_completes_the_commit_of_another_image() {
    for (counter_only, refused) in [(false, true), (true, false)] {
        let mut store = Store {
            counter_only,
            ..Store::default()
        };
        let first = signed("resume-board", "12.1.0", 8, IMAGE);
        let other = signed("resume-board", "12.1.1", 8, IMAGE);
        let mut manager = boot(&mut store);
        manager.verify_update(&first.0, IMAGE, &first.1).unwrap();
        // The outcome of the first attempt is unknown: it changed nothing.
        store.commit_error = Some(RollbackCounterError::Unavailable);
        assert!(
            manager
                .commit_verified_update_with_store(&mut store)
                .is_err()
        );
        commit_then_lose_power(&mut store, &other);
        let retried = manager.commit_verified_update_with_store(&mut store);
        if refused {
            assert_eq!(
                retried,
                Err(RollbackCounterError::Conflict {
                    expected: 0,
                    actual: 8
                }
                .into())
            );
            assert_eq!(manager.firmware_version(), "12.0.0");
            assert_eq!(manager.status(), OtaStatus::Verified);
        } else {
            // As in 13.0: the counter alone cannot tell the images apart.
            assert_eq!(retried.unwrap().version(), "12.1.0");
        }
    }
}

#[test]
fn a_retry_completes_a_recorded_commit_whose_acknowledgement_was_lost() {
    let mut store = Store {
        lose_acknowledgement: true,
        ..Store::default()
    };
    let update = signed("resume-board", "12.1.0", 8, IMAGE);
    let mut manager = boot(&mut store);
    manager.verify_update(&update.0, IMAGE, &update.1).unwrap();
    for unreadable in [None, Some(RollbackCounterError::Unavailable)] {
        // The second attempt cannot read which manifest was recorded.
        store.manifest_error = unreadable;
        assert!(
            manager
                .commit_verified_update_with_store(&mut store)
                .is_err()
        );
        assert_eq!(manager.status(), OtaStatus::Verified);
    }
    let receipt = manager
        .commit_verified_update_with_store(&mut store)
        .unwrap();
    assert_eq!(receipt.version(), "12.1.0");
    assert_eq!((store.counter, store.transitions), (8, 1));
}
