use core::fmt;

/// Failures exposed by a platform rollback-counter implementation.
///
/// Implementations should map device-specific diagnostics to these bounded
/// variants rather than exposing secrets or raw storage contents.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RollbackCounterError {
    /// The counter could not be accessed without proving corruption.
    Unavailable,
    /// The stored state failed the platform's integrity checks.
    CorruptState,
    /// Another writer changed the counter after the caller loaded it.
    Conflict { expected: u64, actual: u64 },
    /// A requested transition would keep or decrease the committed value.
    NonMonotonic { current: u64, proposed: u64 },
}

impl fmt::Display for RollbackCounterError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable => formatter.write_str("rollback counter storage is unavailable"),
            Self::CorruptState => formatter.write_str("rollback counter state is corrupt"),
            Self::Conflict { expected, actual } => write!(
                formatter,
                "rollback counter changed concurrently: expected {expected}, actual {actual}"
            ),
            Self::NonMonotonic { current, proposed } => write!(
                formatter,
                "rollback counter must increase: current {current}, proposed {proposed}"
            ),
        }
    }
}

#[cfg(feature = "std")]
impl std::error::Error for RollbackCounterError {}

/// Platform boundary for persistent OTA anti-rollback state.
///
/// `compare_and_set` must reject a value that is not strictly greater than the
/// currently committed value, must make no change when `expected` differs from
/// that value, and may return `Ok(())` only after `proposed` is durably committed
/// across device reset. Any other error may leave the outcome unknown, for
/// example when a write completed but its acknowledgement was lost; `load` must
/// then return the value actually committed. The implementation owns flash/HSM
/// integrity, wear-leveling, and power-loss atomicity; implementing this trait
/// is not by itself evidence that those hardware guarantees exist.
pub trait RollbackCounterStore {
    /// Loads the last durably committed counter.
    fn load(&mut self) -> Result<u64, RollbackCounterError>;

    /// Atomically commits a strictly increasing counter if the current value
    /// still equals `expected`.
    fn compare_and_set(&mut self, expected: u64, proposed: u64)
    -> Result<(), RollbackCounterError>;

    /// [`Self::compare_and_set`] that also records `manifest_sha256`, the
    /// SHA-256 of the committed manifest's signing bytes, which
    /// `OtaManager::commit_verified_update_with_store` calls.
    ///
    /// An implementation must commit both in one power-loss-safe transition:
    /// `OtaManager::resume_committed_update` refuses an update whose counter
    /// was stored without its digest. The default records nothing, so the
    /// store works as in 13.0 and an interrupted update cannot be resumed.
    /// Implement it together with [`Self::load_committed_manifest`]. Added in
    /// 13.1.
    fn compare_and_set_with_manifest(
        &mut self,
        expected: u64,
        proposed: u64,
        manifest_sha256: &[u8; 32],
    ) -> Result<(), RollbackCounterError> {
        let _ = manifest_sha256;
        self.compare_and_set(expected, proposed)
    }

    /// The digest recorded by [`Self::compare_and_set_with_manifest`] with the
    /// counter [`Self::load`] returns, or `None` when that counter was
    /// committed without one. The default is `None`. Added in 13.1.
    fn load_committed_manifest(&mut self) -> Result<Option<[u8; 32]>, RollbackCounterError> {
        Ok(None)
    }
}
