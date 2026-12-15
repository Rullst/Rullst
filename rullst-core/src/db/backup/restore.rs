use super::previous;
use super::snapshot::{SQLITE_MAGIC, metadata_key, sha256_hex, validate_object_key};
use super::{
    SqliteBackupError, SqliteBackupManager, SqliteBackupRecord, SqliteRestoreOptions,
    SqliteRestoreReport,
};
use crate::storage::StorageError;
use std::io::ErrorKind;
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

struct TempRestoreGuard(PathBuf);

impl Drop for TempRestoreGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

pub(super) async fn restore_key(
    manager: &SqliteBackupManager,
    object_key: &str,
    target_path: &Path,
    options: &SqliteRestoreOptions,
) -> Result<SqliteRestoreReport, SqliteBackupError> {
    validate_object_key(object_key)?;
    validate_target_path(target_path)?;

    if target_path.exists() && !options.overwrite_existing {
        return Err(SqliteBackupError::TargetExists(
            target_path.to_string_lossy().into_owned(),
        ));
    }

    let bytes = manager.storage.get(object_key).await?;
    if bytes.len() > manager.config.max_backup_bytes {
        return Err(SqliteBackupError::SizeLimit {
            actual_bytes: bytes.len() as u64,
            max_bytes: manager.config.max_backup_bytes,
        });
    }
    if !bytes.starts_with(SQLITE_MAGIC) {
        return Err(SqliteBackupError::IntegrityCheckFailed(
            "downloaded backup does not begin with SQLite format 3 header".to_string(),
        ));
    }

    let actual_sha256 = sha256_hex(&bytes);
    verify_checksum(manager, object_key, &bytes, &actual_sha256, options).await?;

    let parent = restore_parent_dir(target_path);
    tokio::fs::create_dir_all(parent)
        .await
        .map_err(|error| SqliteBackupError::Io(format!("create target directory: {error}")))?;

    let id = uuid::Uuid::new_v4().simple().to_string();
    let staged_path = parent.join(format!(".rullst-restore-{id}.tmp"));
    let guard = TempRestoreGuard(staged_path.clone());
    write_staged_file(&guard.0, &bytes)?;

    verify_sqlite_integrity(&guard.0).await?;

    let previous = match tokio::fs::metadata(target_path).await {
        Ok(replaced) => {
            let previous = previous::secure(target_path, options.keep_previous_backup).await?;
            tokio::fs::set_permissions(&guard.0, replaced.permissions())
                .await
                .map_err(|error| {
                    SqliteBackupError::Io(format!("copy permissions of replaced file: {error}"))
                })?;
            previous
        }
        Err(_) => None,
    };

    remove_sqlite_sidecars(target_path).await?;
    replace_target_file(&guard.0, target_path).await?;

    Ok(SqliteRestoreReport {
        object_key: object_key.to_string(),
        target_path: target_path.to_path_buf(),
        sha256: actual_sha256,
        size_bytes: bytes.len() as u64,
        previous_backup_is_raw: previous.as_ref().is_some_and(|copy| copy.raw),
        previous_backup_path: previous.map(|copy| copy.path),
    })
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

async fn verify_checksum(
    manager: &SqliteBackupManager,
    object_key: &str,
    bytes: &[u8],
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
            if meta.size_bytes != bytes.len() as u64 {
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
        Err(StorageError::NotFound(_)) if !options.require_checksum => Ok(()),
        Err(StorageError::NotFound(_)) => Err(SqliteBackupError::IntegrityCheckFailed(
            "backup checksum metadata not found and require_checksum is enabled".to_string(),
        )),
        Err(error) => Err(SqliteBackupError::Storage(error)),
    }
}

fn normalize_sha256_hex(hex: &str) -> Result<String, SqliteBackupError> {
    if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(SqliteBackupError::InvalidConfiguration(
            "expected SHA-256 digest must be 64 hexadecimal characters".to_string(),
        ));
    }
    Ok(hex.to_ascii_lowercase())
}

fn write_staged_file(path: &Path, bytes: &[u8]) -> Result<(), SqliteBackupError> {
    use std::io::Write;

    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut file = opts
        .open(path)
        .map_err(|error| SqliteBackupError::Io(format!("create staged restore file: {error}")))?;
    file.write_all(bytes)
        .map_err(|error| SqliteBackupError::Io(format!("write staged restore file: {error}")))?;
    file.sync_all()
        .map_err(|error| SqliteBackupError::Io(format!("sync staged restore file: {error}")))?;
    Ok(())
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

async fn remove_sqlite_sidecars(target_path: &Path) -> Result<(), SqliteBackupError> {
    for suffix in SIDECARS {
        match tokio::fs::remove_file(with_suffix(target_path, suffix)).await {
            Ok(()) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => {
                return Err(SqliteBackupError::Io(format!(
                    "remove stale SQLite `{suffix}` file: {error}"
                )));
            }
        }
    }
    Ok(())
}

async fn replace_target_file(
    staged_path: &Path,
    target_path: &Path,
) -> Result<(), SqliteBackupError> {
    #[cfg(windows)]
    if target_path.exists() {
        tokio::fs::remove_file(target_path).await.map_err(|error| {
            SqliteBackupError::Io(format!("remove existing target before rename: {error}"))
        })?;
    }
    tokio::fs::rename(staged_path, target_path)
        .await
        .map_err(|error| {
            SqliteBackupError::Io(format!("install restored SQLite database: {error}"))
        })?;
    // Makes the rename durable; Windows cannot open a directory to sync it.
    #[cfg(unix)]
    {
        let parent = restore_parent_dir(target_path).to_path_buf();
        tokio::task::spawn_blocking(move || std::fs::File::open(parent)?.sync_all())
            .await
            .map_err(|error| SqliteBackupError::Io(format!("sync task failed: {error}")))?
            .map_err(|error| {
                SqliteBackupError::Io(format!(
                    "restored SQLite database installed, but syncing its directory failed: {error}"
                ))
            })?;
    }
    Ok(())
}
