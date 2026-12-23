//! Finishing an update whose rollback counter was committed before the
//! device lost power, so its bootloader never selected the new bank.

use super::{
    OtaCommit, OtaError, OtaImageVerifier, OtaManager, OtaManifest, OtaStatus,
    RollbackCounterError, RollbackCounterStore,
};

impl OtaManager {
    /// Starts verifying again the image of the update that `counter_store`
    /// committed last, after a restart between that commit and the bootloader
    /// switch.
    ///
    /// [`Self::commit_verified_update_with_store`] advances the durable
    /// counter before platform code changes the bootloader selection. A power
    /// loss in between leaves the old firmware running with the new counter,
    /// so [`Self::begin_update`] refuses the update already in the inactive
    /// bank as a rollback. When the platform finds, after a start, that the
    /// bank the bootloader started is not the one of the last commit, it
    /// calls this method with the same manifest and signature and feeds the
    /// verifier the image read back from the inactive bank. Then
    /// [`Self::commit_verified_update_with_store`] returns the receipt
    /// without another counter transition.
    ///
    /// Only the exact manifest committed is accepted: its target and strict
    /// Ed25519 signature are checked again, its counter must be the committed
    /// one, and the SHA-256 of its signing bytes must be the one the store
    /// recorded in the same transition
    /// ([`RollbackCounterStore::compare_and_set_with_manifest`]). A lower
    /// counter is [`OtaError::RollbackDetected`]; any other manifest, or a
    /// store that records none (the default), is
    /// [`OtaError::NotTheCommittedUpdate`]. Any pending update is discarded
    /// first. Added in 13.1.
    pub fn resume_committed_update<S: RollbackCounterStore>(
        &mut self,
        manifest: &OtaManifest,
        signature: &[u8],
        counter_store: &mut S,
    ) -> Result<OtaImageVerifier<'_>, OtaError> {
        self.status = OtaStatus::Verifying;
        self.pending_manifest = None;
        match self.check_committed_manifest(manifest, signature, counter_store) {
            Ok(digest) => {
                self.pending_digest = digest;
                self.pending_resumes = true;
                Ok(OtaImageVerifier::new(self, manifest.clone()))
            }
            Err(error) => {
                self.status = OtaStatus::Failed;
                Err(error)
            }
        }
    }

    fn check_committed_manifest<S: RollbackCounterStore>(
        &self,
        manifest: &OtaManifest,
        signature: &[u8],
        counter_store: &mut S,
    ) -> Result<[u8; 32], OtaError> {
        if manifest.target != self.target {
            return Err(OtaError::TargetMismatch);
        }
        if manifest.rollback_counter < self.rollback_counter {
            return Err(OtaError::RollbackDetected {
                current: self.rollback_counter,
                proposed: manifest.rollback_counter,
            });
        }
        // Also when the digest matches, as a store that is not atomic can leave
        // it: this update's counter still has to be committed.
        if manifest.rollback_counter > self.rollback_counter {
            return Err(OtaError::NotTheCommittedUpdate);
        }
        let digest = self.check_signature(manifest, signature)?;
        self.confirm_committed(&digest, counter_store)?;
        Ok(digest)
    }

    /// Whether the store still holds this manager's counter, recorded with
    /// the manifest of that digest.
    fn confirm_committed<S: RollbackCounterStore>(
        &self,
        digest: &[u8; 32],
        counter_store: &mut S,
    ) -> Result<(), OtaError> {
        let actual = counter_store.load()?;
        if actual != self.rollback_counter {
            return Err(RollbackCounterError::Conflict {
                expected: self.rollback_counter,
                actual,
            }
            .into());
        }
        if counter_store.load_committed_manifest()? != Some(*digest) {
            return Err(OtaError::NotTheCommittedUpdate);
        }
        Ok(())
    }

    /// Whether a retried commit may be completed: the store recorded the
    /// pending manifest with its counter, or records none, as in 13.0.
    pub(super) fn may_have_committed_pending<S: RollbackCounterStore>(
        &self,
        counter_store: &mut S,
    ) -> bool {
        counter_store
            .load_committed_manifest()
            .is_ok_and(|digest| digest.is_none_or(|digest| digest == self.pending_digest))
    }

    /// The commit of a resumed update: the counter already moved, so the
    /// store only confirms that nothing was committed since.
    pub(super) fn finish_resumed<S: RollbackCounterStore>(
        &mut self,
        manifest: OtaManifest,
        counter_store: &mut S,
    ) -> Result<OtaCommit, OtaError> {
        if let Err(error) = self.confirm_committed(&self.pending_digest, counter_store) {
            self.status = OtaStatus::Verified;
            return Err(error);
        }
        Ok(self.apply_verified_manifest(manifest))
    }
}
