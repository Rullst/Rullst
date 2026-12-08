use super::{SqliteBackupError, SqliteBackupManager, SqliteBackupRecord};
use crate::storage::StorageError;
use sha2::Digest;
use std::path::PathBuf;

pub(super) const SQLITE_MAGIC: &[u8; 16] = b"SQLite format 3\0";
pub(super) const METADATA_SUFFIX: &str = ".meta.json";
const INDEX_FILE: &str = "index.json";
pub(super) const MAX_INDEX_BYTES: usize = 256 * 1024;

pub(super) struct TempFileGuard(pub(super) PathBuf);

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn validate_relative_key(value: &str, max_len: usize, kind: &str) -> Result<(), SqliteBackupError> {
    if value.is_empty()
        || value.len() > max_len
        || value.contains('\\')
        || value.chars().any(char::is_control)
        || value.split('/').any(|part| matches!(part, "" | "." | ".."))
    {
        return Err(SqliteBackupError::InvalidConfiguration(format!(
            "{kind} must be a non-empty relative slash-separated storage key without `..` or leading/trailing slashes"
        )));
    }
    Ok(())
}

pub(super) fn validate_prefix(prefix: &str) -> Result<(), SqliteBackupError> {
    validate_relative_key(prefix, 256, "prefix")
}

pub(super) fn validate_object_key(key: &str) -> Result<(), SqliteBackupError> {
    validate_relative_key(key, 1024, "backup object key")
}

pub(super) fn sha256_hex(bytes: &[u8]) -> String {
    let digest = sha2::Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn index_key(prefix: &str) -> String {
    format!("{prefix}/{INDEX_FILE}")
}

pub(super) fn metadata_key(object_key: &str) -> String {
    format!("{object_key}{METADATA_SUFFIX}")
}

pub(super) async fn list_backups(
    manager: &SqliteBackupManager,
) -> Result<Vec<SqliteBackupRecord>, SqliteBackupError> {
    let key = index_key(&manager.config.prefix);
    let bytes = match manager.storage.get(&key).await {
        Ok(bytes) => bytes,
        Err(StorageError::NotFound(_)) => return Ok(Vec::new()),
        Err(error) => return Err(SqliteBackupError::Storage(error)),
    };
    if bytes.len() > MAX_INDEX_BYTES {
        return Err(SqliteBackupError::IntegrityCheckFailed(
            "backup index exceeds 256 KiB limit".to_string(),
        ));
    }
    serde_json::from_slice(&bytes).map_err(|error| {
        SqliteBackupError::IntegrityCheckFailed(format!("invalid backup index: {error}"))
    })
}

async fn prepare_staging_file(
    manager: &SqliteBackupManager,
) -> Result<(TempFileGuard, String, String), SqliteBackupError> {
    let staging_dir = match &manager.config.staging_dir {
        Some(dir) => dir.clone(),
        None => std::env::temp_dir(),
    };
    tokio::fs::create_dir_all(&staging_dir)
        .await
        .map_err(|error| SqliteBackupError::Io(format!("create staging directory: {error}")))?;

    let id = uuid::Uuid::new_v4().simple().to_string();
    let temp_path = staging_dir.join(format!("rullst-sqlite-backup-{id}.db"));
    let guard = TempFileGuard(temp_path.clone());
    let temp_path_str = temp_path
        .to_str()
        .ok_or_else(|| SqliteBackupError::Io("staging path is not valid UTF-8".to_string()))?
        .to_string();

    Ok((guard, temp_path_str, id))
}

pub(super) async fn backup_pool(
    manager: &SqliteBackupManager,
    pool: &rullst_orm::RullstPool,
    driver: &str,
) -> Result<SqliteBackupRecord, SqliteBackupError> {
    if !driver.eq_ignore_ascii_case("sqlite") {
        return Err(SqliteBackupError::UnsupportedDriver(driver.to_string()));
    }

    let (guard, temp_path_str, id) = prepare_staging_file(manager).await?;

    sqlx::query("VACUUM INTO ?")
        .bind(&temp_path_str)
        .execute(pool)
        .await
        .map_err(|error| SqliteBackupError::Database(error.to_string()))?;

    finalize_snapshot(manager, &guard.0, &id).await
}

#[cfg(any(
    feature = "drivers-all",
    feature = "strict-sqlite",
    feature = "queue-sqlite"
))]
pub(crate) async fn backup_sqlite_file(
    manager: &SqliteBackupManager,
    db_path: &std::path::Path,
) -> Result<SqliteBackupRecord, SqliteBackupError> {
    use sqlx::{ConnectOptions as _, Connection as _};

    let (guard, temp_path_str, id) = prepare_staging_file(manager).await?;
    let options = sqlx::sqlite::SqliteConnectOptions::new().filename(db_path);
    let mut conn = sqlx::sqlite::SqliteConnection::connect_with(&options)
        .await
        .map_err(|error| SqliteBackupError::Database(error.to_string()))?;

    let vacuum_result = sqlx::query("VACUUM INTO ?")
        .bind(&temp_path_str)
        .execute(&mut conn)
        .await;
    let _ = conn.close().await;
    vacuum_result.map_err(|error| SqliteBackupError::Database(error.to_string()))?;

    finalize_snapshot(manager, &guard.0, &id).await
}

pub(super) async fn finalize_snapshot(
    manager: &SqliteBackupManager,
    staged_path: &std::path::Path,
    id: &str,
) -> Result<SqliteBackupRecord, SqliteBackupError> {
    let bytes = tokio::fs::read(staged_path)
        .await
        .map_err(|error| SqliteBackupError::Io(format!("read snapshot file: {error}")))?;

    if bytes.len() > manager.config.max_backup_bytes {
        return Err(SqliteBackupError::SizeLimit {
            actual_bytes: bytes.len() as u64,
            max_bytes: manager.config.max_backup_bytes,
        });
    }
    if !bytes.starts_with(SQLITE_MAGIC) {
        return Err(SqliteBackupError::IntegrityCheckFailed(
            "VACUUM INTO output does not begin with SQLite format 3 header".to_string(),
        ));
    }

    let now = jiff::Timestamp::now();
    let created_at_utc = crate::rfc3339::format_utc(now, crate::rfc3339::Fraction::Millis);
    let compact_stamp = compact_utc_stamp(&created_at_utc);
    let short_id = id.get(..8).unwrap_or(id);
    let object_key = format!("{}/{compact_stamp}-{short_id}.db", manager.config.prefix);
    let record = SqliteBackupRecord {
        object_key: object_key.clone(),
        sha256: sha256_hex(&bytes),
        size_bytes: bytes.len() as u64,
        created_at_utc,
    };

    manager.storage.put(&object_key, &bytes).await?;
    let meta_json = serde_json::to_vec(&record)
        .map_err(|error| SqliteBackupError::Io(format!("serialize backup metadata: {error}")))?;
    manager
        .storage
        .put(&metadata_key(&object_key), &meta_json)
        .await?;

    let mut index = list_backups(manager).await?;
    index.insert(0, record.clone());
    let evicted = if let Some(retention) = manager.config.retention_count
        && index.len() > retention
    {
        index.split_off(retention)
    } else {
        Vec::new()
    };

    let index_json = serde_json::to_vec(&index)
        .map_err(|error| SqliteBackupError::Io(format!("serialize backup index: {error}")))?;
    manager
        .storage
        .put(&index_key(&manager.config.prefix), &index_json)
        .await?;

    for old in evicted {
        let _ = manager.storage.delete(&old.object_key).await;
        let _ = manager.storage.delete(&metadata_key(&old.object_key)).await;
    }

    Ok(record)
}

pub(super) fn compact_utc_stamp(created_at_utc: &str) -> String {
    let secs = created_at_utc.split('.').next().unwrap_or(created_at_utc);
    let digits: String = secs
        .trim_end_matches('Z')
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    format!("{digits}Z")
}
