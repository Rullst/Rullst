//! Automatic online SQLite backups (`VACUUM INTO`) and integrity-checked restores.
//!
//! Snapshots are produced using SQLite's `VACUUM INTO` engine so WAL transactions
//! are included safely without pausing live traffic, checksummed with SHA-256,
//! uploaded to [`crate::storage::Storage`] (local disk, S3, R2, or Bunny Edge
//! Storage), and pruned according to configurable retention limits.
//!
//! Cloud providers (`storage-s3`) share the explicit credential and loopback
//! boundary of [`crate::storage`]; S3, R2, and Bunny Storage are verified in CI
//! with offline mocks and loopback HTTP fixtures (no live cloud account).

mod index;
#[cfg(any(
    feature = "strict-sqlite",
    feature = "drivers-all",
    feature = "queue-sqlite"
))]
mod previous;
/// Without a SQLite driver a restore stops at its integrity check, before
/// the replaced database is examined.
#[cfg(not(any(
    feature = "strict-sqlite",
    feature = "drivers-all",
    feature = "queue-sqlite"
)))]
mod previous {
    #[allow(dead_code)] // never constructed without a SQLite driver
    pub(super) struct PreviousCopy {
        pub(super) path: std::path::PathBuf,
        pub(super) raw: bool,
    }

    #[cfg_attr(mutants, mutants::skip)]
    pub(super) async fn secure(
        _target: &std::path::Path,
        _keep: bool,
    ) -> Result<Option<PreviousCopy>, super::SqliteBackupError> {
        Err(super::SqliteBackupError::UnsupportedDriver(
            "sqlite driver is not enabled in this build".to_string(),
        ))
    }
}
mod restore;
mod settings;
mod snapshot;
mod staging;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod edge_tests;
#[cfg(all(
    test,
    any(
        feature = "strict-sqlite",
        feature = "drivers-all",
        feature = "queue-sqlite"
    )
))]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod index_tests;
#[cfg(all(test, feature = "storage-s3"))]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod limits_tests;
#[cfg(all(
    test,
    any(
        feature = "strict-sqlite",
        feature = "drivers-all",
        feature = "queue-sqlite"
    )
))]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod restore_safety_tests;
#[cfg(all(
    test,
    any(
        feature = "strict-sqlite",
        feature = "drivers-all",
        feature = "queue-sqlite"
    )
))]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod staging_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests;

use crate::scheduler::{Scheduler, SchedulerError};
use crate::storage::{Storage, StorageError};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub use settings::sqlite_path_from_url;

/// Default maximum SQLite backup payload size (64 MiB).
pub(super) const DEFAULT_MAX_BACKUP_BYTES: usize = 64 * 1024 * 1024;
/// Upper bound enforced on configured backup payloads (256 MiB, aligned with CloudStorageConfig).
pub(super) const MAX_ALLOWED_BACKUP_BYTES: usize = 256 * 1024 * 1024;
/// Default retention count when none is overridden.
const DEFAULT_RETENTION_COUNT: usize = 14;
/// Maximum retained snapshots tracked in a single backup index.
pub(super) const MAX_RETENTION_COUNT: usize = 256;

/// Strongly-typed errors returned by SQLite backup and restore operations.
#[derive(Debug, thiserror::Error, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SqliteBackupError {
    /// Backup was invoked against a non-SQLite database or a build without SQLite support.
    #[error("SQLite backup/restore unsupported for driver `{0}`")]
    UnsupportedDriver(String),
    /// Invalid backup prefix, limits, retention count, target path, or project settings.
    #[error("invalid SQLite backup configuration: {0}")]
    InvalidConfiguration(String),
    /// Database query or SQLite command failed.
    #[error("SQLite backup database error: {0}")]
    Database(String),
    /// Destination storage backend reported a failure.
    #[error("backup storage error: {0}")]
    Storage(#[from] StorageError),
    /// Local staging or filesystem replacement error.
    #[error("backup filesystem I/O error: {0}")]
    Io(String),
    /// Backup payload failed magic-header, SHA-256 checksum, or `PRAGMA integrity_check`.
    #[error("SQLite backup integrity check failed: {0}")]
    IntegrityCheckFailed(String),
    /// Backup payload exceeded the configured byte ceiling.
    #[error("SQLite backup size ({actual_bytes} bytes) exceeds limit ({max_bytes} bytes)")]
    SizeLimit {
        /// Observed size of the snapshot or downloaded backup object.
        actual_bytes: u64,
        /// Configured ceiling in bytes.
        max_bytes: usize,
    },
    /// Restore target already exists and `overwrite_existing` was false.
    #[error("restore target `{0}` already exists (pass overwrite_existing / --force to replace)")]
    TargetExists(String),
    /// No backup entries exist under the configured storage prefix.
    #[error("no SQLite backups found in configured storage")]
    NoBackupsFound,
    /// The restore target is held open by another connection or process (a
    /// running application in WAL mode, or a transaction); nothing was changed.
    #[error(
        "SQLite database `{0}` is in use by another connection or process; stop the application before restoring"
    )]
    DatabaseInUse(String),
}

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
        }
    }
}

/// Configuration controlling snapshot naming, byte limits, retention, and local staging.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SqliteBackupConfig {
    prefix: String,
    max_backup_bytes: usize,
    retention_count: Option<usize>,
    staging_dir: Option<PathBuf>,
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

    /// Sets the maximum accepted snapshot byte size (`1..=256 MiB`).
    pub fn with_max_backup_bytes(mut self, max_bytes: usize) -> Self {
        self.max_backup_bytes = max_bytes;
        self
    }

    /// Sets how many recent backups are kept; older snapshots are deleted.
    ///
    /// `None` deletes nothing. The index then lists the newest 256
    /// snapshots: older ones leave the index but stay in storage, where
    /// [`SqliteBackupManager::restore_key`] can still restore them by key.
    pub fn with_retention_count(mut self, count: Option<usize>) -> Self {
        self.retention_count = count;
        self
    }

    /// Sets the local directory in which `VACUUM INTO` stages each snapshot
    /// (default: the system temporary directory).
    ///
    /// It is created if missing and needs room for one complete copy of the
    /// database. Each run stages in its own `rullst-sqlite-backup-<id>`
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

    /// Configured object prefix inside [`Storage`].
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
        if self.max_backup_bytes == 0 || self.max_backup_bytes > MAX_ALLOWED_BACKUP_BYTES {
            return Err(SqliteBackupError::InvalidConfiguration(format!(
                "max_backup_bytes must be between 1 and {MAX_ALLOWED_BACKUP_BYTES}"
            )));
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
    /// before swapping (see [`SqliteBackupManager::restore_key`]).
    pub keep_previous_backup: bool,
}

impl Default for SqliteRestoreOptions {
    fn default() -> Self {
        Self::new()
    }
}

impl SqliteRestoreOptions {
    /// Safe defaults: refuse overwrite, require checksum verification, keep a
    /// copy of the replaced database.
    pub fn new() -> Self {
        Self {
            overwrite_existing: false,
            expected_sha256: None,
            require_checksum: true,
            keep_previous_backup: true,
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

/// Coordinates online SQLite snapshots, scheduled uploads, listing, and safe restores.
#[derive(Clone, Debug)]
pub struct SqliteBackupManager {
    pub(crate) storage: Storage,
    pub(crate) config: SqliteBackupConfig,
}

impl SqliteBackupManager {
    /// Creates a new backup manager with validated configuration.
    ///
    /// A cloud destination (`storage-s3`) must accept objects of
    /// `max_backup_bytes`: `CloudStorageConfig::new` keeps 16 MiB, so raise it
    /// with `CloudStorageConfig::with_limits` (up to 256 MiB, with a deadline
    /// of at most 120 seconds per request that must fit an upload of that
    /// size) or lower the backup limit. A smaller cloud limit is
    /// [`SqliteBackupError::InvalidConfiguration`] here rather than a failed
    /// upload later. [`SqliteBackupManager::from_project_dir`] sizes its cloud
    /// destination from the backup limit itself.
    pub fn new(storage: Storage, config: SqliteBackupConfig) -> Result<Self, SqliteBackupError> {
        config.validate()?;
        #[cfg(feature = "storage-s3")]
        if let Some((cloud_max, _)) = storage.cloud_limits()
            && cloud_max < config.max_backup_bytes
        {
            return Err(SqliteBackupError::InvalidConfiguration(format!(
                "the cloud storage object limit ({cloud_max} bytes) is below max_backup_bytes ({} bytes); \
                 raise it with CloudStorageConfig::with_limits or lower the backup limit",
                config.max_backup_bytes
            )));
        }
        Ok(Self { storage, config })
    }

    /// Builds a manager from project `.env`, process environment, and `Rullst.toml`.
    ///
    /// Resolves the runtime environment as [`crate::Server`] does; in `staging` and
    /// `production`, missing settings or `mock_*` cloud credentials fail closed.
    pub fn from_project_dir(project_dir: impl AsRef<Path>) -> Result<Self, SqliteBackupError> {
        settings::from_project_dir(project_dir.as_ref())
    }

    /// Underlying storage destination.
    pub fn storage(&self) -> &Storage {
        &self.storage
    }

    /// Validated backup configuration.
    pub fn config(&self) -> &SqliteBackupConfig {
        &self.config
    }

    /// Captures a consistent online SQLite snapshot from `pool` via `VACUUM INTO`,
    /// uploads the snapshot and checksum sidecar, and updates the retention index.
    pub async fn backup_pool(
        &self,
        pool: &rullst_orm::RullstPool,
        driver: &str,
    ) -> Result<SqliteBackupRecord, SqliteBackupError> {
        snapshot::backup_pool(self, pool, driver).await
    }

    /// Captures a consistent online snapshot directly from a SQLite database file path.
    #[cfg(any(
        feature = "drivers-all",
        feature = "strict-sqlite",
        feature = "queue-sqlite"
    ))]
    pub(crate) async fn backup_sqlite_file(
        &self,
        db_path: &Path,
    ) -> Result<SqliteBackupRecord, SqliteBackupError> {
        snapshot::backup_sqlite_file(self, db_path).await
    }

    /// Captures an online snapshot using the globally initialized [`rullst_orm::Orm`] pool.
    pub async fn backup_orm(&self) -> Result<SqliteBackupRecord, SqliteBackupError> {
        let pool = rullst_orm::Orm::try_pool()
            .map_err(|error| SqliteBackupError::Database(error.to_string()))?;
        let driver = rullst_orm::Orm::try_driver()
            .map_err(|error| SqliteBackupError::Database(error.to_string()))?;
        self.backup_pool(pool, driver).await
    }

    /// Lists recorded snapshots newest-first from `<prefix>/index.json`.
    ///
    /// An entry whose key is not a snapshot directly under the prefix
    /// (`<prefix>/<name>.db`) is skipped with a warning, so a tampered index
    /// can never make a backup delete, or `restore_latest` install, an object
    /// outside the prefix.
    pub async fn list_backups(&self) -> Result<Vec<SqliteBackupRecord>, SqliteBackupError> {
        index::list_backups(self).await
    }

    /// Downloads `object_key`, verifies magic bytes, SHA-256, and `PRAGMA integrity_check`,
    /// and atomically installs it at `target_path`.
    ///
    /// Stop the application first. Before an existing database is replaced it
    /// is opened with an exclusive lock: a connection holding it open in WAL
    /// mode, or inside a transaction, makes the restore fail with
    /// [`SqliteBackupError::DatabaseInUse`] and change nothing; an idle
    /// connection in rollback-journal mode holds no lock and cannot be seen.
    /// With `keep_previous_backup`, a new file
    /// `<target>.pre-restore-<UTC time>-<id>.bak` (never an existing one)
    /// receives a `VACUUM INTO` copy of the database with every committed
    /// transaction, those still in its `-wal` included. A file SQLite cannot
    /// read (not a database, or damaged) is copied unchanged instead, with
    /// its `-wal`, `-shm` and `-journal` files beside the copy
    /// ([`SqliteRestoreReport::previous_backup_is_raw`]), so a damaged
    /// database can still be replaced. The restored file takes the
    /// permissions of the file it replaces (owner-only for a new one), and
    /// its directory is synced after the rename on Unix.
    pub async fn restore_key(
        &self,
        object_key: &str,
        target_path: impl AsRef<Path>,
        options: &SqliteRestoreOptions,
    ) -> Result<SqliteRestoreReport, SqliteBackupError> {
        restore::restore_key(self, object_key, target_path.as_ref(), options).await
    }

    /// Restores the newest snapshot recorded in `<prefix>/index.json`.
    pub async fn restore_latest(
        &self,
        target_path: impl AsRef<Path>,
        options: &SqliteRestoreOptions,
    ) -> Result<SqliteRestoreReport, SqliteBackupError> {
        let records = self.list_backups().await?;
        let latest = records.first().ok_or(SqliteBackupError::NoBackupsFound)?;
        self.restore_key(&latest.object_key, target_path, options)
            .await
    }

    /// Registers a recurring online backup job on [`Scheduler`] using `cron_expr`.
    pub fn schedule_on(
        &self,
        scheduler: Scheduler,
        cron_expr: &str,
    ) -> Result<Scheduler, SchedulerError> {
        let manager = self.clone();
        scheduler.task(cron_expr, move || {
            let manager = manager.clone();
            async move {
                match manager.backup_orm().await {
                    Ok(record) => {
                        tracing::info!(
                            object_key = %record.object_key,
                            size_bytes = record.size_bytes,
                            "SQLite online backup completed"
                        );
                    }
                    Err(error) => {
                        tracing::error!(error = %error, "SQLite online backup failed");
                    }
                }
            }
        })
    }
}
