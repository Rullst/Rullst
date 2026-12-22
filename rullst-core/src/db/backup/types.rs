//! Backup records, configuration, restore options and restore reports.

use super::{
    DEFAULT_MAX_BACKUP_BYTES, DEFAULT_RETENTION_COUNT, MAX_RETENTION_COUNT, SqliteBackupError,
    snapshot,
};
use crate::storage::stream::StreamPolicy;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Recorded metadata for one stored SQLite snapshot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct SqliteBackupRecord {
    /// Storage object key holding the SQLite snapshot file.
    pub object_key: String,
    /// Lowercase hexadecimal SHA-256 digest of the snapshot bytes.
    pub sha256: String,
    /// Exact snapshot byte length.
    pub size_bytes: u64,
    /// RFC 3339 UTC timestamp recorded when the snapshot was captured.
    pub created_at_utc: String,
    /// The source database's `PRAGMA journal_mode` (lowercase, such as `wal`
    /// or `delete`), which a restore gives back to a WAL database. `None` in
    /// records written by 13.1.0-rc.1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub journal_mode: Option<String>,
}

impl SqliteBackupRecord {
    /// Constructs a validated backup record.
    pub fn new(
        object_key: impl Into<String>,
        sha256: impl Into<String>,
        size_bytes: u64,
        created_at_utc: impl Into<String>,
    ) -> Self {
        Self {
            object_key: object_key.into(),
            sha256: sha256.into(),
            size_bytes,
            created_at_utc: created_at_utc.into(),
            journal_mode: None,
        }
    }

    /// Records the source database's journal mode (stored lowercase).
    pub fn with_journal_mode(mut self, journal_mode: impl Into<String>) -> Self {
        self.journal_mode = Some(super::journal::normalize(&journal_mode.into()));
        self
    }
}

/// Configuration controlling snapshot naming, byte limits, retention, and local staging.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SqliteBackupConfig {
    pub(super) prefix: String,
    pub(super) max_backup_bytes: usize,
    pub(super) retention_count: Option<usize>,
    pub(super) staging_dir: Option<PathBuf>,
    /// Buffer and request sizes of snapshot transfers (lowered by tests).
    pub(super) stream: StreamPolicy,
}

impl Default for SqliteBackupConfig {
    fn default() -> Self {
        Self::new()
    }
}

impl SqliteBackupConfig {
    /// Creates default settings (`prefix = "backups/sqlite"`, 64 MiB limit, retain 14 snapshots).
    pub fn new() -> Self {
        Self {
            prefix: "backups/sqlite".to_string(),
            max_backup_bytes: DEFAULT_MAX_BACKUP_BYTES,
            retention_count: Some(DEFAULT_RETENTION_COUNT),
            staging_dir: None,
            stream: StreamPolicy::default(),
        }
    }

    /// Sets the relative storage key prefix (e.g. `"prod/sqlite"`).
    ///
    /// Use one prefix per application and environment, with one writer: two
    /// applications, or staging and production, sharing a prefix share one
    /// index, prune each other's snapshots, and a restore of the latest
    /// snapshot can install the other one's database. Backups in one process
    /// update the index one at a time; separate processes on one prefix are
    /// not coordinated.
    pub fn with_prefix(mut self, prefix: impl Into<String>) -> Self {
        self.prefix = prefix.into();
        self
    }

    /// Sets the largest snapshot a backup uploads or a restore downloads, in
    /// bytes (at least 1; 64 MiB by default).
    ///
    /// Snapshots are streamed, so memory use does not grow with this limit,
    /// and there is no ceiling of its own: raise it to the size of the
    /// database. A backup checks the database's pages in use against it
    /// before writing the copy, and the copy itself before uploading it; a
    /// restore checks the snapshot's recorded size before downloading it.
    /// The destination's own limits still apply (S3 and R2 take objects
    /// above 5 GiB only in parts, which needs the `storage-multipart`
    /// feature).
    pub fn with_max_backup_bytes(mut self, max_bytes: usize) -> Self {
        self.max_backup_bytes = max_bytes;
        self
    }

    /// Sets how many recent backups are kept; older snapshots are deleted.
    ///
    /// `None` deletes nothing. The index then lists the newest 256
    /// snapshots: older ones leave the index but stay in storage, where
    /// [`SqliteBackupManager::restore_key`](super::SqliteBackupManager::restore_key) can still restore them by key.
    pub fn with_retention_count(mut self, count: Option<usize>) -> Self {
        self.retention_count = count;
        self
    }

    /// Sets the local directory in which `VACUUM INTO` stages each snapshot
    /// (default: the system temporary directory).
    ///
    /// It is created if missing and needs room for one complete copy of the
    /// database, which a backup checks before writing it
    /// ([`SqliteBackupError::InsufficientSpace`]). Each run stages in its own `rullst-sqlite-backup-<id>`
    /// directory inside it, removed when the run ends; on Unix that
    /// directory is created with mode `0700`, and on Windows it inherits this
    /// directory's access control list, so on Windows choose a directory
    /// other users cannot read (the per-user temporary directory is one).
    /// A run removes `rullst-sqlite-backup-*` entries older than a day that
    /// a killed run left here.
    pub fn with_staging_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.staging_dir = Some(dir.into());
        self
    }

    /// Configured object prefix inside [`Storage`](crate::storage::Storage).
    pub fn prefix(&self) -> &str {
        &self.prefix
    }

    /// Configured maximum snapshot byte limit.
    pub fn max_backup_bytes(&self) -> usize {
        self.max_backup_bytes
    }

    /// Configured maximum retained snapshot count.
    pub fn retention_count(&self) -> Option<usize> {
        self.retention_count
    }

    /// Optional local staging directory used during snapshot capture.
    pub fn staging_dir(&self) -> Option<&Path> {
        self.staging_dir.as_deref()
    }

    /// Validates all configuration bounds and key-prefix rules.
    pub fn validate(&self) -> Result<(), SqliteBackupError> {
        snapshot::validate_prefix(&self.prefix)?;
        if self.max_backup_bytes == 0 {
            return Err(SqliteBackupError::InvalidConfiguration(
                "max_backup_bytes must be at least 1".to_string(),
            ));
        }
        if let Some(count) = self.retention_count
            && (count == 0 || count > MAX_RETENTION_COUNT)
        {
            return Err(SqliteBackupError::InvalidConfiguration(format!(
                "retention_count must be between 1 and {MAX_RETENTION_COUNT}"
            )));
        }
        Ok(())
    }
}

/// Options governing how a downloaded SQLite backup replaces a target database file.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SqliteRestoreOptions {
    /// Whether an existing database file at the target path may be replaced.
    pub overwrite_existing: bool,
    /// Optional expected lowercase SHA-256 hex digest overriding `.meta.json`.
    pub expected_sha256: Option<String>,
    /// Reject restores when neither `expected_sha256` nor `.meta.json` is present.
    pub require_checksum: bool,
    /// Keep a copy of the replaced database, `<target>.pre-restore-<UTC time>-<id>.bak`,
    /// before swapping (see [`SqliteBackupManager::restore_key`](super::SqliteBackupManager::restore_key)).
    pub keep_previous_backup: bool,
    /// The caller confirms the application is stopped. Needed to replace a
    /// database in rollback-journal mode, where an idle connection holds no
    /// lock and the restore's in-use check cannot see it.
    pub application_stopped: bool,
}

impl Default for SqliteRestoreOptions {
    fn default() -> Self {
        Self::new()
    }
}

impl SqliteRestoreOptions {
    /// Safe defaults: refuse overwrite, require checksum verification, keep a
    /// copy of the replaced database, and do not assume the application is
    /// stopped.
    pub fn new() -> Self {
        Self {
            overwrite_existing: false,
            expected_sha256: None,
            require_checksum: true,
            keep_previous_backup: true,
            application_stopped: false,
        }
    }

    /// Allows or forbids replacing an existing database file.
    pub fn with_overwrite_existing(mut self, overwrite: bool) -> Self {
        self.overwrite_existing = overwrite;
        self
    }

    /// Pins an explicit expected lowercase SHA-256 hex digest.
    pub fn with_expected_sha256(mut self, sha256: impl Into<String>) -> Self {
        self.expected_sha256 = Some(sha256.into());
        self
    }

    /// Controls whether missing checksum metadata fails the restore.
    pub fn with_require_checksum(mut self, require: bool) -> Self {
        self.require_checksum = require;
        self
    }

    /// Controls whether a copy of the database at `target_path` is kept before it is replaced.
    pub fn with_keep_previous_backup(mut self, keep: bool) -> Self {
        self.keep_previous_backup = keep;
        self
    }

    /// Confirms that no application has the database open, which a restore
    /// over a rollback-journal database requires (`db:restore --app-stopped`).
    pub fn with_application_stopped(mut self, stopped: bool) -> Self {
        self.application_stopped = stopped;
        self
    }
}

/// Summary returned after an integrity-checked restore succeeds.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SqliteRestoreReport {
    /// Source storage key that was restored.
    pub object_key: String,
    /// Destination filesystem path written.
    pub target_path: PathBuf,
    /// Verified lowercase SHA-256 digest of the restored SQLite file.
    pub sha256: String,
    /// Exact byte size of the restored database file.
    pub size_bytes: u64,
    /// Copy of the replaced database (`<target>.pre-restore-<UTC time>-<id>.bak`), if any.
    pub previous_backup_path: Option<PathBuf>,
    /// Whether `previous_backup_path` holds the replaced files unchanged
    /// because SQLite could not read them as a database: its `-wal`, `-shm`
    /// and `-journal` files, when there were any, are beside it under the
    /// same name plus the suffix. Otherwise it is one self-contained
    /// `VACUUM INTO` copy with every committed transaction.
    pub previous_backup_is_raw: bool,
}
