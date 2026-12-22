//! Shared bounded file format for local AI audit evidence.

use serde::{Serialize, de::DeserializeOwned};
use std::{
    fs::{File, OpenOptions},
    io::{self, Write},
    marker::PhantomData,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

#[path = "durable_audit_flush.rs"]
mod flush;
use flush::Flushed;
#[path = "durable_audit_frame.rs"]
mod frame;
use frame::{decode_file, encode_frame};
#[cfg(test)]
use frame::{decode_frame, sha256_hex};
#[path = "durable_audit_room.rs"]
mod room;
use room::KeptRoom;
pub(crate) use room::Reservation;

/// Maximum supported size for one durable local AI audit file (16 MiB).
pub const MAX_AI_AUDIT_BYTES: u64 = 16 * 1024 * 1024;
/// Maximum number of events retained in one durable local AI audit file.
pub const MAX_AI_AUDIT_RECORDS: usize = 4_096;

const MIN_AI_AUDIT_BYTES: u64 = 512;
const MAX_AI_AUDIT_RECORD_BYTES: usize = 16 * 1024;
const LENGTH_HEX_BYTES: usize = 8;
const DIGEST_HEX_BYTES: usize = 64;
const FRAME_PREFIX_BYTES: usize = LENGTH_HEX_BYTES + 1 + DIGEST_HEX_BYTES + 1;

/// Typed local AI audit failures. Paths and event bodies are deliberately omitted.
#[derive(Clone, Debug, thiserror::Error, Eq, PartialEq)]
#[non_exhaustive]
pub enum DurableAuditError {
    /// The byte quota is zero, too small, or above the crate ceiling.
    #[error("AI audit capacity must be between 512 bytes and 16 MiB")]
    InvalidCapacity,
    /// The target path is empty.
    #[error("AI audit path cannot be empty")]
    InvalidPath,
    /// The target exists but is a symlink, directory, or another non-file type.
    #[error("AI audit target must be a regular non-symlink file")]
    UnsafeFileType,
    /// The configured byte quota would be exceeded.
    #[error("AI audit byte capacity is exhausted")]
    CapacityExceeded,
    /// The fixed record-count quota would be exceeded.
    #[error("AI audit record capacity is exhausted")]
    RecordCapacityExceeded,
    /// One event cannot fit in the bounded frame format.
    #[error("AI audit record exceeds the per-record encoding limit")]
    RecordTooLarge,
    /// A new event violates the semantic contract for its audit stream.
    #[error("AI audit event is invalid: {reason}")]
    InvalidEvent {
        /// Bounded static diagnostic without event data.
        reason: &'static str,
    },
    /// The existing file does not contain a valid event stream.
    #[error("AI audit record {record} is corrupt: {reason}")]
    CorruptRecord {
        /// One-based record number; zero identifies the file header.
        record: usize,
        /// Bounded static diagnostic without event or path data.
        reason: &'static str,
    },
    /// The file length changed outside this writer.
    #[error("AI audit file changed outside the active writer")]
    ExternalModification,
    /// A prior durability or partial-write recovery operation was inconclusive.
    #[error("AI audit writer is unhealthy and must be reopened")]
    UnhealthyWriter,
    /// A completed write could not be confirmed durable.
    #[error("AI audit write completed but durability could not be confirmed")]
    DurabilityUncertain,
    /// A partial write could not be rolled back to the previous boundary.
    #[error("AI audit partial-write recovery failed")]
    RecoveryFailed,
    /// The in-process serialization lock was poisoned.
    #[error("AI audit lock is unavailable")]
    LockUnavailable,
    /// An append handed to Tokio's blocking pool did not report back (the
    /// runtime shut down or the task panicked), so whether its record was
    /// written and flushed is unknown (13.1).
    #[error("AI audit append was interrupted before its outcome was known")]
    AppendInterrupted,
    /// A filesystem operation failed. Only the operation and error kind are exposed.
    #[error("AI audit {operation} failed: {kind:?}")]
    Io {
        /// Stable operation label.
        operation: &'static str,
        /// Portable I/O category without a path or event body.
        kind: io::ErrorKind,
    },
    /// JSON encoding failed without exposing event data.
    #[error("AI audit event encoding failed")]
    Encoding,
}

/// Current bounded state of a durable local AI audit file.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DurableAuditSnapshot {
    records: usize,
    bytes: u64,
    max_bytes: u64,
}

impl DurableAuditSnapshot {
    /// Number of validated records in the file.
    #[must_use]
    pub const fn records(self) -> usize {
        self.records
    }

    /// Current file length, including the version header and frame metadata.
    #[must_use]
    pub const fn bytes(self) -> u64 {
        self.bytes
    }

    /// Configured hard file-size ceiling.
    #[must_use]
    pub const fn max_bytes(self) -> u64 {
        self.max_bytes
    }
}

pub(crate) trait DurableAuditRecord: Serialize + DeserializeOwned {
    const MAGIC: &'static [u8];

    fn validate(&self) -> Result<(), &'static str>;
}

struct AuditState {
    file: File,
    bytes: u64,
    records: usize,
    healthy: bool,
    kept: KeptRoom,
}

/// One audit file, shared by the clones of its [`DurableAuditLog`].
struct Shared {
    /// The file, its validated length and counters: held while a frame is
    /// checked and written, and while [`DurableAuditLog::entries`] re-reads.
    state: Mutex<AuditState>,
    /// The flush that confirms written frames; see `durable_audit_flush.rs`.
    /// Taken before `state` whenever both are held.
    flushed: Mutex<Flushed>,
    max_bytes: u64,
}

pub(crate) struct DurableAuditLog<E> {
    shared: Arc<Shared>,
    event: PhantomData<fn() -> E>,
}

impl<E> Clone for DurableAuditLog<E> {
    fn clone(&self) -> Self {
        Self {
            shared: Arc::clone(&self.shared),
            event: PhantomData,
        }
    }
}

impl<E> DurableAuditLog<E>
where
    E: DurableAuditRecord,
{
    pub(crate) fn try_open(path: impl Into<PathBuf>) -> Result<Self, DurableAuditError> {
        Self::try_open_with_max_bytes(path, MAX_AI_AUDIT_BYTES)
    }

    pub(crate) fn try_open_with_max_bytes(
        path: impl Into<PathBuf>,
        max_bytes: u64,
    ) -> Result<Self, DurableAuditError> {
        if !(MIN_AI_AUDIT_BYTES..=MAX_AI_AUDIT_BYTES).contains(&max_bytes) {
            return Err(DurableAuditError::InvalidCapacity);
        }
        let path = path.into();
        validate_target(&path)?;
        let mut file = open_audit_file(&path)?;
        let metadata = file
            .metadata()
            .map_err(|error| io_failure("metadata", &error))?;
        if !metadata.is_file() {
            return Err(DurableAuditError::UnsafeFileType);
        }
        if metadata.len() > max_bytes {
            return Err(DurableAuditError::CapacityExceeded);
        }

        let (bytes, records) = if metadata.len() == 0 {
            file.write_all(E::MAGIC)
                .map_err(|error| io_failure("initialize", &error))?;
            file.sync_data()
                .map_err(|error| io_failure("initialize sync", &error))?;
            (E::MAGIC.len() as u64, 0)
        } else {
            let (bytes, events) = decode_file::<E>(&mut file, max_bytes)?;
            (bytes, events.len())
        };

        let flushed = Flushed::new(&file, bytes)?;
        Ok(Self {
            shared: Arc::new(Shared {
                state: Mutex::new(AuditState {
                    file,
                    bytes,
                    records,
                    healthy: true,
                    kept: KeptRoom::default(),
                }),
                flushed: Mutex::new(flushed),
                max_bytes,
            }),
            event: PhantomData,
        })
    }

    pub(crate) fn append(&self, event: E) -> Result<(), DurableAuditError> {
        self.append_reserving(event, Reservation::None)
    }

    /// Appends `event` with `reservation` (see [`Reservation`]) and returns
    /// once a flush that began after its frame was written has succeeded.
    pub(crate) fn append_reserving(
        &self,
        event: E,
        reservation: Reservation,
    ) -> Result<(), DurableAuditError> {
        let end = self.write_frame(&event, reservation)?;
        self.flush_through(end)
    }

    /// Checks and writes the frame of `event`, and returns the file length
    /// after it. The frame is written but not yet flushed.
    fn write_frame(&self, event: &E, reservation: Reservation) -> Result<u64, DurableAuditError> {
        event
            .validate()
            .map_err(|reason| DurableAuditError::InvalidEvent { reason })?;
        let payload = serde_json::to_vec(event).map_err(|_| DurableAuditError::Encoding)?;
        let frame = encode_frame(&payload)?;
        let mut state = self
            .shared
            .state
            .lock()
            .map_err(|_| DurableAuditError::LockUnavailable)?;
        ensure_writer_state(&state, self.shared.max_bytes, frame.len(), reservation)?;

        let previous_bytes = state.bytes;
        #[cfg(windows)]
        position_at_end(&mut state.file, previous_bytes)?;
        if let Err(write_error) = state.file.write_all(&frame) {
            return Err(recover_partial_write(
                &mut state,
                previous_bytes,
                &write_error,
            ));
        }
        state.bytes = state
            .bytes
            .checked_add(frame.len() as u64)
            .ok_or(DurableAuditError::CapacityExceeded)?;
        state.records = state.records.saturating_add(1);
        state.kept = state.kept.after(frame.len() as u64, reservation);
        Ok(state.bytes)
    }

    /// Re-reads and validates the whole file while holding the lock that
    /// every append needs, so appends wait for it.
    pub(crate) fn entries(&self) -> Result<Vec<E>, DurableAuditError> {
        let mut state = self
            .shared
            .state
            .lock()
            .map_err(|_| DurableAuditError::LockUnavailable)?;
        if !state.healthy {
            return Err(DurableAuditError::UnhealthyWriter);
        }
        verify_unchanged(&state)?;
        let (bytes, events) = decode_file::<E>(&mut state.file, self.shared.max_bytes)?;
        state.bytes = bytes;
        state.records = events.len();
        Ok(events)
    }

    pub(crate) fn snapshot(&self) -> Result<DurableAuditSnapshot, DurableAuditError> {
        let state = self
            .shared
            .state
            .lock()
            .map_err(|_| DurableAuditError::LockUnavailable)?;
        if !state.healthy {
            return Err(DurableAuditError::UnhealthyWriter);
        }
        verify_unchanged(&state)?;
        Ok(DurableAuditSnapshot {
            records: state.records,
            bytes: state.bytes,
            max_bytes: self.shared.max_bytes,
        })
    }
}

fn open_audit_file(path: &Path) -> Result<File, DurableAuditError> {
    let mut options = OpenOptions::new();
    #[cfg(not(windows))]
    options.read(true).append(true).create(true);
    // A Windows append handle lacks the write-data access that `set_len`
    // needs, so a partial write could never be rolled back there. Open for
    // writing instead; `position_at_end` places every frame at the end.
    #[cfg(windows)]
    options.read(true).write(true).create(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;

        // Close the validate/open race: even if the path is exchanged after
        // `symlink_metadata`, the kernel must reject a final-component link.
        options.custom_flags(libc::O_NOFOLLOW);
    }
    options
        .open(path)
        .map_err(|error| io_failure("open", &error))
}

/// Moves the Windows write handle to the end before a frame is written, where
/// O_APPEND puts it on Unix. Same single-writer assumption as on Unix: one
/// `DurableAuditLog` owns the file, its mutex serializes this seek with the
/// write, and growth by any other writer is `ExternalModification`.
#[cfg(windows)]
// Compiled only on Windows; the Linux mutation gate cannot run it.
#[cfg_attr(mutants, mutants::skip)]
fn position_at_end(file: &mut File, expected_bytes: u64) -> Result<(), DurableAuditError> {
    use std::io::{Seek, SeekFrom};
    let end = file
        .seek(SeekFrom::End(0))
        .map_err(|error| io_failure("seek", &error))?;
    if end != expected_bytes {
        return Err(DurableAuditError::ExternalModification);
    }
    Ok(())
}

fn validate_target(path: &Path) -> Result<(), DurableAuditError> {
    if path.as_os_str().is_empty() {
        return Err(DurableAuditError::InvalidPath);
    }
    match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => {
            Err(DurableAuditError::UnsafeFileType)
        }
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(io_failure("metadata", &error)),
    }
}

fn ensure_writer_state(
    state: &AuditState,
    max_bytes: u64,
    frame_bytes: usize,
    reservation: Reservation,
) -> Result<(), DurableAuditError> {
    if !state.healthy {
        return Err(DurableAuditError::UnhealthyWriter);
    }
    verify_unchanged(state)?;
    state.kept.check(
        state.records,
        state.bytes,
        max_bytes,
        frame_bytes as u64,
        reservation,
    )
}

fn verify_unchanged(state: &AuditState) -> Result<(), DurableAuditError> {
    let length = state
        .file
        .metadata()
        .map_err(|error| io_failure("metadata", &error))?
        .len();
    if length != state.bytes {
        return Err(DurableAuditError::ExternalModification);
    }
    Ok(())
}

/// Truncates a partly written frame away and returns the append's error.
fn recover_partial_write(
    state: &mut AuditState,
    previous_bytes: u64,
    write_error: &io::Error,
) -> DurableAuditError {
    if state.file.set_len(previous_bytes).is_err() || state.file.sync_data().is_err() {
        state.healthy = false;
        return DurableAuditError::RecoveryFailed;
    }
    io_failure("append", write_error)
}

fn io_failure(operation: &'static str, error: &io::Error) -> DurableAuditError {
    DurableAuditError::Io {
        operation,
        kind: error.kind(),
    }
}

#[cfg(test)]
#[path = "durable_audit_tests.rs"]
mod tests;
