//! The error and snapshot types of the durable local AI audit files.

use std::io;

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
    /// The file is open in a trail, so its end cannot be repaired, or it is
    /// being repaired, so a trail cannot open it (13.1).
    #[error("AI audit file is in use")]
    InUse,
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

/// What a trail's `discard_torn_tail` did to the end of its file (13.1).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
#[must_use]
pub enum DurableAuditRepair {
    /// The file is complete or missing; nothing was changed.
    NotNeeded,
    /// The unfinished append, or the unfinished creation of the file, was
    /// removed.
    UnfinishedRemoved {
        /// Bytes the file lost.
        bytes: u64,
    },
    /// The last record was intact without its newline, and got it back. No
    /// record was removed.
    NewlineRestored,
}

/// Current bounded state of a durable local AI audit file.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DurableAuditSnapshot {
    pub(super) records: usize,
    pub(super) bytes: u64,
    pub(super) max_bytes: u64,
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
