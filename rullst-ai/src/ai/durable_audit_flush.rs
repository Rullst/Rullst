//! Group commit for [`DurableAuditLog`]: one `sync_data` confirms every frame
//! written before it began, so concurrent appends share a flush instead of
//! waiting for one flush each.

use super::{DurableAuditError, DurableAuditLog, DurableAuditRecord, Reservation, io_failure};
use std::fs::File;

/// A second handle to the audit file, used only to flush it, and the file
/// length that the last successful flush confirmed.
pub(super) struct Flushed {
    file: File,
    through: u64,
    /// Successful flushes, so tests can count them.
    #[cfg(test)]
    flushes: usize,
    /// Makes the next flush fail, as a failed `sync_data` would.
    #[cfg(test)]
    fail_next: bool,
}

impl Flushed {
    /// `bytes` is the length the opening step read back or wrote and synced.
    pub(super) fn new(file: &File, bytes: u64) -> Result<Self, DurableAuditError> {
        let file = file
            .try_clone()
            .map_err(|error| io_failure("open", &error))?;
        Ok(Self {
            file,
            through: bytes,
            #[cfg(test)]
            flushes: 0,
            #[cfg(test)]
            fail_next: false,
        })
    }

    fn sync(&mut self) -> std::io::Result<()> {
        #[cfg(test)]
        if std::mem::take(&mut self.fail_next) {
            return Err(std::io::Error::other("injected flush failure"));
        }
        self.file.sync_data()?;
        #[cfg(test)]
        {
            self.flushes += 1;
        }
        Ok(())
    }
}

impl<E> DurableAuditLog<E>
where
    E: DurableAuditRecord,
{
    /// Returns once the file is flushed at least through `end`, the length
    /// after a frame this caller wrote. Frames are written under `state`, so
    /// the length read under it before `sync_data` counts only complete
    /// frames, and a successful flush confirms all of them. A caller whose
    /// frame an earlier flush already covered returns at once; a failed
    /// flush marks the writer unhealthy, and every caller it did not cover
    /// gets `DurabilityUncertain`.
    pub(super) fn flush_through(&self, end: u64) -> Result<(), DurableAuditError> {
        let mut flushed = self
            .shared
            .flushed
            .lock()
            .map_err(|_| DurableAuditError::LockUnavailable)?;
        if flushed.through >= end {
            return Ok(());
        }
        let target = {
            let state = self
                .shared
                .state
                .lock()
                .map_err(|_| DurableAuditError::LockUnavailable)?;
            if !state.healthy {
                return Err(DurableAuditError::DurabilityUncertain);
            }
            state.bytes
        };
        if flushed.sync().is_err() {
            if let Ok(mut state) = self.shared.state.lock() {
                state.healthy = false;
            }
            return Err(DurableAuditError::DurabilityUncertain);
        }
        flushed.through = target;
        Ok(())
    }
}

impl<E> DurableAuditLog<E>
where
    E: DurableAuditRecord + Send + 'static,
{
    /// [`append_reserving`](Self::append_reserving) on Tokio's blocking
    /// pool, so neither the lock wait nor the flush holds a runtime worker;
    /// on the calling thread when no Tokio runtime is running. The append
    /// still completes if the caller stops waiting for it.
    pub(crate) async fn append_off_worker(
        &self,
        event: E,
        reservation: Reservation,
    ) -> Result<(), DurableAuditError> {
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return self.append_reserving(event, reservation);
        };
        let log = self.clone();
        runtime
            .spawn_blocking(move || log.append_reserving(event, reservation))
            .await
            .unwrap_or(Err(DurableAuditError::AppendInterrupted))
    }
}

#[cfg(test)]
#[path = "durable_audit_flush_tests.rs"]
mod tests;
