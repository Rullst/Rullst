use super::journal::{self, FileMode};
use super::snapshot::{SQLITE_MAGIC, metadata_key, validate_object_key};
use super::{
    SqliteBackupError, SqliteBackupManager, SqliteBackupRecord, SqliteRestoreOptions,
    SqliteRestoreReport,
};
use super::{install, previous};
use crate::storage::StorageError;
use crate::storage::stream::{self, space};
use std::path::{Path, PathBuf};
use subtle::ConstantTimeEq;

/// Files SQLite keeps beside a database.
pub(super) const SIDECARS: [&str; 3] = ["-wal", "-shm", "-journal"];

/// `path` with `suffix` appended to its file name.
pub(super) fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

/// Removes the staged file, and any `-wal`, `-shm` or `-journal` SQLite
/// left beside it, unless the restore installed it.
pub(super) struct TempRestoreGuard(pub(super) PathBuf);

impl Drop for TempRestoreGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
        for suffix in SIDECARS {
            let _ = std::fs::remove_file(with_suffix(&self.0, suffix));
        }
    }
}

pub(super) async fn restore_key(
    manager: &SqliteBackupManager,
    object_key: &str,
    target_path: &Path,
    options: &SqliteRestoreOptions,
) -> Result<SqliteRestoreReport, SqliteBackupError> {
    restore(manager, object_key, target_path, options)
        .await
        .map(|(report, _)| report)
}

/// [`restore_key`], with the largest buffer the download held.
pub(super) async fn restore(
    manager: &SqliteBackupManager,
    object_key: &str,
    target_path: &Path,
    options: &SqliteRestoreOptions,
) -> Result<(SqliteRestoreReport, usize), SqliteBackupError> {
    validate_object_key(object_key)?;
    validate_target_path(target_path)?;

    let replacing = tokio::fs::try_exists(target_path)
        .await
        .map_err(|error| SqliteBackupError::Io(format!("check restore target: {error}")))?;
    if replacing && is_empty_directory(target_path).await {
        return Err(SqliteBackupError::Io(format!(
            "an empty directory has the database's name, probably left by an interrupted \
             restore: remove it with `rmdir {0}`, look for `.rullst-restore-*.old-*` files \
             beside it that belong to the database, and restore again",
            target_path.display()
        )));
    }
    if replacing && !options.overwrite_existing {
        return Err(SqliteBackupError::TargetExists(
            target_path.to_string_lossy().into_owned(),
        ));
    }
    // The link stays, and the database it leads to is replaced.
    let requested = target_path;
    let resolved = if replacing {
        behind_link(target_path).await?
    } else {
        None
    };
    let target_path = resolved.as_deref().unwrap_or(target_path);
    let target_mode = if replacing {
        Some(journal::file_mode(target_path).await?)
    } else {
        None
    };
    if target_mode == Some(FileMode::Rollback) && !options.application_stopped {
        return Err(SqliteBackupError::InUseUnknown(
            target_path.to_string_lossy().into_owned(),
        ));
    }

    // The checksum source and the size are known before anything is written.
    let metadata = expected_record(manager, object_key, options).await?;
    let max_bytes = manager.config.max_backup_bytes;
    let max = u64::try_from(max_bytes).unwrap_or(u64::MAX);
    let size = match &metadata {
        Some(record) => record.size_bytes,
        None => manager.storage.metadata(object_key).await?.size_bytes,
    };
    if size > max {
        return Err(SqliteBackupError::SizeLimit {
            actual_bytes: size,
            max_bytes,
        });
    }

    let parent = restore_parent_dir(target_path);
    tokio::fs::create_dir_all(parent)
        .await
        .map_err(|error| SqliteBackupError::Io(format!("create target directory: {error}")))?;
    // The temporary file, and the copy of the replaced database kept beside it.
    let kept = if replacing && options.keep_previous_backup {
        copied_bytes(target_path).await.map_err(|error| {
            SqliteBackupError::Io(format!("read the replaced file's metadata: {error}"))
        })?
    } else {
        0
    };
    space::ensure_room(parent, size.saturating_add(kept))
        .map_err(SqliteBackupError::from_stream)?;

    let id = uuid::Uuid::new_v4().simple().to_string();
    let staged_path = parent.join(format!(".rullst-restore-{id}.tmp"));
    let guard = TempRestoreGuard(staged_path.clone());
    let received = manager
        .storage
        .get_to_file(object_key, &staged_path, max, &manager.config.stream)
        .await
        .map_err(SqliteBackupError::from_stream)?;
    if !received.head.starts_with(SQLITE_MAGIC) {
        return Err(SqliteBackupError::IntegrityCheckFailed(
            "downloaded backup does not begin with SQLite format 3 header".to_string(),
        ));
    }
    let actual_sha256 = stream::hex(&received.sha256);
    verify_checksum(metadata.as_ref(), received.len, &actual_sha256, options)?;
    // The source's recorded mode; without one (a snapshot taken before it
    // was recorded, or a restore pinned with `expected_sha256`), the mode of
    // the database being replaced.
    let wal = match metadata.and_then(|record| record.journal_mode) {
        Some(mode) => journal::is_wal(&mode),
        None => target_mode == Some(FileMode::Wal),
    };

    // SQLite holds the staged file open while it checks it, and Windows
    // cannot delete an open file. The checks therefore run in their own task
    // holding the guard: if this restore is dropped meanwhile, the task still
    // closes its connections and only then drops the guard, which removes
    // the file.
    let checks = tokio::spawn(async move {
        let checked = check_staged(&guard.0, wal).await;
        (guard, checked)
    });
    let (guard, checked) = checks
        .await
        .map_err(|error| SqliteBackupError::Io(format!("check task failed: {error}")))?;
    checked?;

    let previous = if replacing {
        let replaced = tokio::fs::metadata(target_path).await.map_err(|error| {
            SqliteBackupError::Io(format!("read the replaced file's metadata: {error}"))
        })?;
        let previous = previous::secure(target_path, options.keep_previous_backup).await?;
        tokio::fs::set_permissions(&guard.0, replaced.permissions())
            .await
            .map_err(|error| {
                SqliteBackupError::Io(format!("copy permissions of replaced file: {error}"))
            })?;
        previous
    } else {
        None
    };

    // A target that did not exist is never replaced: if an application
    // created it during the download, the restore fails with `TargetExists`.
    install::install(&guard.0, target_path, &id, replacing).await?;

    let report = SqliteRestoreReport {
        object_key: object_key.to_string(),
        target_path: requested.to_path_buf(),
        sha256: actual_sha256,
        size_bytes: received.len,
        previous_backup_is_raw: previous.as_ref().is_some_and(|copy| copy.raw),
        previous_backup_path: previous.map(|copy| copy.path),
    };
    Ok((report, received.largest_buffer))
}

/// The most a copy of the database at `target` can take. Its `-wal` counts
/// like the file itself: one self-contained copy holds the transactions
/// still in it, and an unchanged copy has every sidecar file beside it.
pub(super) async fn copied_bytes(target: &Path) -> std::io::Result<u64> {
    let mut bytes = tokio::fs::metadata(target).await?.len();
    for suffix in SIDECARS {
        match tokio::fs::metadata(with_suffix(target, suffix)).await {
            Ok(sidecar) => bytes = bytes.saturating_add(sidecar.len()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    Ok(bytes)
}

/// `PRAGMA integrity_check` on the staged copy, then WAL mode when `wal`;
/// each closes its connection before returning.
async fn check_staged(staged: &Path, wal: bool) -> Result<(), SqliteBackupError> {
    verify_sqlite_integrity(staged).await?;
    if wal {
        journal::switch_to_wal(staged).await?;
    }
    Ok(())
}

/// Whether `path` is a directory (not a link to one) with nothing in it, as
/// a restore killed while it reserved the database's name leaves it.
async fn is_empty_directory(path: &Path) -> bool {
    // `read_dir` follows a link, `symlink_metadata` does not.
    let directory = tokio::fs::symlink_metadata(path)
        .await
        .is_ok_and(|metadata| metadata.is_dir());
    if !directory {
        return false;
    }
    match tokio::fs::read_dir(path).await {
        Ok(mut entries) => matches!(entries.next_entry().await, Ok(None)),
        Err(_) => false,
    }
}

/// The file a symbolic link at `path` leads to, or `None` when `path` is not
/// a link. Renaming over a link replaces the link and leaves its database as
/// it was; SQLite too keeps the `-wal` beside the file and not the link.
async fn behind_link(path: &Path) -> Result<Option<PathBuf>, SqliteBackupError> {
    let failed =
        |error| SqliteBackupError::Io(format!("resolve the restore target's link: {error}"));
    let metadata = tokio::fs::symlink_metadata(path).await.map_err(failed)?;
    if !metadata.file_type().is_symlink() {
        return Ok(None);
    }
    tokio::fs::canonicalize(path)
        .await
        .map(Some)
        .map_err(failed)
}

pub(super) fn restore_parent_dir(target_path: &Path) -> &Path {
    match target_path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    }
}

fn validate_target_path(target_path: &Path) -> Result<(), SqliteBackupError> {
    let s = target_path.to_string_lossy();
    if s.is_empty() || s == ":memory:" {
        return Err(SqliteBackupError::InvalidConfiguration(
            "restore target path must refer to a filesystem SQLite database".to_string(),
        ));
    }
    Ok(())
}

/// The record to check the download against: `None` when `expected_sha256`
/// pins the digest (validated here), or when no metadata exists and
/// `require_checksum` is off.
async fn expected_record(
    manager: &SqliteBackupManager,
    object_key: &str,
    options: &SqliteRestoreOptions,
) -> Result<Option<SqliteBackupRecord>, SqliteBackupError> {
    if let Some(expected) = &options.expected_sha256 {
        normalize_sha256_hex(expected)?;
        return Ok(None);
    }
    match manager.storage.get(&metadata_key(object_key)).await {
        Ok(meta_bytes) => {
            let meta: SqliteBackupRecord =
                serde_json::from_slice(&meta_bytes).map_err(|error| {
                    SqliteBackupError::IntegrityCheckFailed(format!(
                        "invalid backup metadata sidecar: {error}"
                    ))
                })?;
            if meta.object_key != object_key {
                return Err(SqliteBackupError::IntegrityCheckFailed(
                    "backup metadata object_key does not match requested key".to_string(),
                ));
            }
            normalize_sha256_hex(&meta.sha256)?;
            Ok(Some(meta))
        }
        Err(StorageError::NotFound(_)) => {
            // A missing snapshot is reported as missing, not as missing metadata.
            manager.storage.metadata(object_key).await?;
            if options.require_checksum {
                Err(SqliteBackupError::IntegrityCheckFailed(
                    "backup checksum metadata not found and require_checksum is enabled"
                        .to_string(),
                ))
            } else {
                Ok(None)
            }
        }
        Err(error) => Err(SqliteBackupError::Storage(error)),
    }
}

/// Compares the downloaded length and SHA-256 with `expected_sha256` or the
/// metadata record.
fn verify_checksum(
    metadata: Option<&SqliteBackupRecord>,
    len: u64,
    actual_sha256: &str,
    options: &SqliteRestoreOptions,
) -> Result<(), SqliteBackupError> {
    if let Some(expected) = &options.expected_sha256 {
        let normalized = normalize_sha256_hex(expected)?;
        if !bool::from(actual_sha256.as_bytes().ct_eq(normalized.as_bytes())) {
            return Err(SqliteBackupError::IntegrityCheckFailed(
                "backup SHA-256 digest does not match expected_sha256".to_string(),
            ));
        }
        return Ok(());
    }
    let Some(meta) = metadata else {
        return Ok(());
    };
    if meta.size_bytes != len {
        return Err(SqliteBackupError::IntegrityCheckFailed(
            "backup byte size does not match metadata sidecar".to_string(),
        ));
    }
    let expected = normalize_sha256_hex(&meta.sha256)?;
    if !bool::from(actual_sha256.as_bytes().ct_eq(expected.as_bytes())) {
        return Err(SqliteBackupError::IntegrityCheckFailed(
            "backup SHA-256 digest does not match metadata sidecar".to_string(),
        ));
    }
    Ok(())
}

fn normalize_sha256_hex(hex: &str) -> Result<String, SqliteBackupError> {
    if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(SqliteBackupError::InvalidConfiguration(
            "expected SHA-256 digest must be 64 hexadecimal characters".to_string(),
        ));
    }
    Ok(hex.to_ascii_lowercase())
}

async fn verify_sqlite_integrity(staged_path: &Path) -> Result<(), SqliteBackupError> {
    #[cfg(any(
        feature = "strict-sqlite",
        feature = "drivers-all",
        feature = "queue-sqlite"
    ))]
    {
        use sqlx::Connection as _;

        let options = sqlx::sqlite::SqliteConnectOptions::new()
            .filename(staged_path)
            .read_only(true);
        let mut conn = sqlx::sqlite::SqliteConnection::connect_with(&options)
            .await
            .map_err(|error| {
                SqliteBackupError::IntegrityCheckFailed(format!(
                    "open staged SQLite database: {error}"
                ))
            })?;

        let results: Result<Vec<String>, sqlx::Error> =
            sqlx::query_scalar("PRAGMA integrity_check")
                .fetch_all(&mut conn)
                .await;
        let _ = conn.close().await;

        let rows = results.map_err(|error| {
            SqliteBackupError::IntegrityCheckFailed(format!(
                "PRAGMA integrity_check failed: {error}"
            ))
        })?;
        if let [only] = rows.as_slice()
            && only.eq_ignore_ascii_case("ok")
        {
            Ok(())
        } else {
            let summary = rows.into_iter().take(4).collect::<Vec<_>>().join("; ");
            Err(SqliteBackupError::IntegrityCheckFailed(format!(
                "PRAGMA integrity_check reported: {summary}"
            )))
        }
    }
    #[cfg(not(any(
        feature = "strict-sqlite",
        feature = "drivers-all",
        feature = "queue-sqlite"
    )))]
    {
        let _ = staged_path;
        Err(SqliteBackupError::UnsupportedDriver(
            "sqlite driver is not enabled in this build".to_string(),
        ))
    }
}
