//! Automatic online SQLite backups (`VACUUM INTO`) and integrity-checked restores.
//!
//! Snapshots are produced using SQLite's `VACUUM INTO`, a consistent copy
//! that includes the transactions still in the write-ahead log, checksummed
//! with SHA-256, uploaded to [`crate::storage::Storage`] (local disk, S3, R2,
//! or Bunny Edge Storage), and pruned according to configurable retention
//! limits. `VACUUM INTO` reads the whole database inside one read
//! transaction: in WAL mode writers keep committing while it runs; in
//! rollback-journal mode its shared lock keeps writers from committing until
//! the copy ends (they wait up to their busy timeout, then fail with
//! "database is locked").
//!
//! The snapshot's metadata records the source's journal mode, because
//! `VACUUM INTO` writes its copy in rollback-journal mode; a restore puts a
//! WAL database back in WAL mode.
//!
//! Snapshots are streamed: a backup writes the copy to its staging
//! directory, hashes it and uploads it in 64 KiB buffers (on S3 and R2, in
//! parts above 5 GiB with the `storage-multipart` feature), and a restore
//! writes the snapshot to a temporary file beside the database as it arrives. Memory
//! use does not grow with the database; checksums and file writes run off
//! the async runtime threads. The size limit
//! ([`SqliteBackupConfig::with_max_backup_bytes`], `RULLST_BACKUP_MAX_MIB`)
//! is 64 MiB by default and can be raised without a ceiling of its own.
//!
//! Cloud providers (`storage-s3`) share the explicit credential and loopback
//! boundary of [`crate::storage`]; S3, R2, and Bunny Storage are verified in CI
//! with offline mocks and loopback HTTP fixtures (no live cloud account).

mod database_url;
mod index;
mod install;
mod journal;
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
mod types;
#[cfg(any(
    feature = "strict-sqlite",
    feature = "drivers-all",
    feature = "queue-sqlite"
))]
mod unchanged_close;

#[cfg(all(
    test,
    any(
        feature = "strict-sqlite",
        feature = "drivers-all",
        feature = "queue-sqlite"
    )
))]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod cancel_tests;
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
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod install_tests;
#[cfg(all(
    test,
    any(
        feature = "strict-sqlite",
        feature = "drivers-all",
        feature = "queue-sqlite"
    )
))]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod journal_tests;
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
mod preserved_files_tests;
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
#[cfg(all(
    test,
    any(
        feature = "strict-sqlite",
        feature = "drivers-all",
        feature = "queue-sqlite"
    )
))]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod streaming_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests;
#[cfg(all(
    test,
    any(
        feature = "strict-sqlite",
        feature = "drivers-all",
        feature = "queue-sqlite"
    )
))]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod url_tests;

use crate::scheduler::{Scheduler, SchedulerError};
use crate::storage::stream::StreamError;
use crate::storage::{Storage, StorageError};
use std::path::Path;

pub use database_url::sqlite_path_from_url;
pub use types::{
    SqliteBackupConfig, SqliteBackupRecord, SqliteRestoreOptions, SqliteRestoreReport,
};

/// Default maximum SQLite backup payload size (64 MiB).
pub(super) const DEFAULT_MAX_BACKUP_BYTES: usize = 64 * 1024 * 1024;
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
    /// The restore target is in rollback-journal mode, where an idle
    /// connection holds no lock, so the restore cannot tell whether the
    /// application still has it open; nothing was changed. Stop the
    /// application and confirm it with
    /// [`SqliteRestoreOptions::with_application_stopped`] (`db:restore --app-stopped`).
    #[error(
        "SQLite database `{0}` is in rollback-journal mode, where an idle connection holds no lock, so the restore cannot tell whether the application still has it open; stop the application, then confirm with --app-stopped (SqliteRestoreOptions::with_application_stopped)"
    )]
    InUseUnknown(String),
    /// The filesystem that would hold the backup's staged copy, the stored
    /// snapshot or the restore's temporary file has less room available than
    /// it needs; nothing was written there. Checked on Unix and Windows.
    #[error(
        "not enough disk space in `{path}`: {needed_bytes} bytes needed, {available_bytes} available"
    )]
    InsufficientSpace {
        /// Directory whose filesystem was checked.
        path: String,
        /// Bytes the step needs.
        needed_bytes: u64,
        /// Bytes available to this process there.
        available_bytes: u64,
    },
}

impl SqliteBackupError {
    /// The error a failed streaming transfer reports.
    pub(super) fn from_stream(error: StreamError) -> Self {
        match error {
            StreamError::Storage(error) => Self::Storage(error),
            StreamError::TooLarge { at_least, max } => Self::SizeLimit {
                actual_bytes: at_least,
                max_bytes: usize::try_from(max).unwrap_or(usize::MAX),
            },
            StreamError::InsufficientSpace {
                path,
                needed,
                available,
            } => Self::InsufficientSpace {
                path: path.to_string_lossy().into_owned(),
                needed_bytes: needed,
                available_bytes: available,
            },
            StreamError::Io(message) => Self::Io(message),
            StreamError::Cancelled => Self::Io("the transfer was cancelled".to_string()),
        }
    }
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
    /// Snapshots are streamed to and from the destination, so a cloud
    /// destination's object limit (`CloudStorageConfig::with_limits`), which
    /// bounds the objects `Storage::put` and `Storage::get` hold in memory,
    /// does not limit them; `max_backup_bytes` does. Each streamed request
    /// has the cloud client's deadline, or one second per MiB it moves when
    /// that is longer.
    pub fn new(storage: Storage, config: SqliteBackupConfig) -> Result<Self, SqliteBackupError> {
        config.validate()?;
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
        snapshot::backup_sqlite_file(self, db_path)
            .await
            .map(|(record, _)| record)
    }

    /// Captures an online snapshot using the globally initialized [`rullst_orm::Orm`](struct@rullst_orm::Orm) pool.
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
    /// Stop the application first and start it only after this returns: one
    /// that opens the database while its files are being replaced can keep the
    /// old content, and nothing reports it. An existing database in rollback-journal
    /// mode, where an idle connection holds no lock, is replaced only with
    /// [`SqliteRestoreOptions::with_application_stopped`]; without it the
    /// restore fails with [`SqliteBackupError::InUseUnknown`] before anything
    /// is downloaded. Before an existing database is replaced it is opened
    /// with an exclusive lock: a connection holding it open in WAL mode, or
    /// inside a transaction, makes the restore fail with
    /// [`SqliteBackupError::DatabaseInUse`] and change nothing.
    ///
    /// The restored database gets the journal mode the snapshot's source had
    /// ([`SqliteBackupRecord::journal_mode`]): a WAL database comes back in
    /// WAL mode. A snapshot without a recorded mode (taken by 13.1.0-rc.1, or
    /// restored with `expected_sha256` instead of its metadata) gets the mode
    /// of the database it replaces.
    ///
    /// The snapshot is written to a new temporary file in the target's
    /// directory as it arrives (a few chunks at a time, never whole in
    /// memory) and checksummed there, off the async runtime threads; it is synced, checked, and
    /// renamed over the target. Before the download, the snapshot's size
    /// (from its metadata, or the storage) must be within `max_backup_bytes`
    /// and the target's filesystem must have room for it, plus, when a copy
    /// of the replaced database is kept, the size of that database and its
    /// `-wal`, `-shm` and `-journal` files
    /// ([`SqliteBackupError::InsufficientSpace`]). A restore whose future is
    /// dropped removes its temporary file and leaves the target as it was,
    /// unless the final rename had already started, which then completes. The replaced database's `-wal`, `-shm` and
    /// `-journal` files are set aside first and removed only once the new
    /// file is in place, so no old `-wal` is applied to it; if the rename
    /// fails they are put back and the replaced database is left as it was.
    /// When `target_path` did not exist, a database that appears there during
    /// the restore is never replaced: the restore fails with
    /// [`SqliteBackupError::TargetExists`], or, when it had already set aside
    /// sidecar files left at that path by an earlier database, with
    /// [`SqliteBackupError::Io`] naming where it kept them.
    /// When `target_path` is a symbolic link, the database it leads to is
    /// replaced and the link stays; the copy below is then beside that
    /// database.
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
