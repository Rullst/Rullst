use super::index;
use super::staging::{self, StagingDir};
use super::{SqliteBackupError, SqliteBackupManager, SqliteBackupRecord};
use sha2::Digest;

pub(super) const SQLITE_MAGIC: &[u8; 16] = b"SQLite format 3\0";
pub(super) const METADATA_SUFFIX: &str = ".meta.json";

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

pub(super) fn metadata_key(object_key: &str) -> String {
    format!("{object_key}{METADATA_SUFFIX}")
}

/// This run's private staging directory and the UTF-8 path `VACUUM INTO` writes.
async fn prepare_staging(
    manager: &SqliteBackupManager,
) -> Result<(StagingDir, String), SqliteBackupError> {
    let staging = staging::create(manager.config.staging_dir()).await?;
    let snapshot_path = staging
        .snapshot_path()
        .to_str()
        .ok_or_else(|| SqliteBackupError::Io("staging path is not valid UTF-8".to_string()))?
        .to_string();
    Ok((staging, snapshot_path))
}

pub(super) async fn backup_pool(
    manager: &SqliteBackupManager,
    pool: &rullst_orm::RullstPool,
    driver: &str,
) -> Result<SqliteBackupRecord, SqliteBackupError> {
    if !driver.eq_ignore_ascii_case("sqlite") {
        return Err(SqliteBackupError::UnsupportedDriver(driver.to_string()));
    }

    let (staging, snapshot_path) = prepare_staging(manager).await?;
    let database = |error: sqlx::Error| SqliteBackupError::Database(error.to_string());

    // One connection reads the mode and takes the snapshot.
    let mut conn = pool.acquire().await.map_err(database)?;
    let journal_mode: String = sqlx::query_scalar("PRAGMA journal_mode")
        .fetch_one(&mut *conn)
        .await
        .map_err(database)?;
    sqlx::query("VACUUM INTO ?")
        .bind(&snapshot_path)
        .execute(&mut *conn)
        .await
        .map_err(database)?;
    drop(conn);

    finalize_snapshot(
        manager,
        staging.snapshot_path(),
        staging.id(),
        Some(journal_mode),
    )
    .await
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
    use sqlx::Connection as _;

    let (staging, snapshot_path) = prepare_staging(manager).await?;
    let options = sqlx::sqlite::SqliteConnectOptions::new().filename(db_path);
    let mut conn = sqlx::sqlite::SqliteConnection::connect_with(&options)
        .await
        .map_err(|error| SqliteBackupError::Database(error.to_string()))?;

    let journal_mode: Result<String, sqlx::Error> = sqlx::query_scalar("PRAGMA journal_mode")
        .fetch_one(&mut conn)
        .await;
    let vacuum_result = match journal_mode {
        Ok(mode) => sqlx::query("VACUUM INTO ?")
            .bind(&snapshot_path)
            .execute(&mut conn)
            .await
            .map(|_| mode),
        Err(error) => Err(error),
    };
    let _ = conn.close().await;
    let journal_mode =
        vacuum_result.map_err(|error| SqliteBackupError::Database(error.to_string()))?;

    finalize_snapshot(
        manager,
        staging.snapshot_path(),
        staging.id(),
        Some(journal_mode),
    )
    .await
}

pub(super) async fn finalize_snapshot(
    manager: &SqliteBackupManager,
    staged_path: &std::path::Path,
    id: &str,
    journal_mode: Option<String>,
) -> Result<SqliteBackupRecord, SqliteBackupError> {
    // Checked from the file's size, before the snapshot is read into memory.
    let staged_bytes = tokio::fs::metadata(staged_path)
        .await
        .map_err(|error| SqliteBackupError::Io(format!("read snapshot file: {error}")))?
        .len();
    let max_bytes = manager.config.max_backup_bytes;
    if staged_bytes > u64::try_from(max_bytes).unwrap_or(u64::MAX) {
        return Err(SqliteBackupError::SizeLimit {
            actual_bytes: staged_bytes,
            max_bytes,
        });
    }
    let bytes = tokio::fs::read(staged_path)
        .await
        .map_err(|error| SqliteBackupError::Io(format!("read snapshot file: {error}")))?;
    if !bytes.starts_with(SQLITE_MAGIC) {
        return Err(SqliteBackupError::IntegrityCheckFailed(
            "VACUUM INTO output does not begin with SQLite format 3 header".to_string(),
        ));
    }
    let (bytes, sha256) = tokio::task::spawn_blocking(move || {
        let digest = sha256_hex(&bytes);
        (bytes, digest)
    })
    .await
    .map_err(|error| SqliteBackupError::Io(format!("checksum task failed: {error}")))?;

    let now = jiff::Timestamp::now();
    let created_at_utc = crate::rfc3339::format_utc(now, crate::rfc3339::Fraction::Millis);
    let compact_stamp = compact_utc_stamp(&created_at_utc);
    let short_id = id.get(..8).unwrap_or(id);
    let object_key = format!("{}/{compact_stamp}-{short_id}.db", manager.config.prefix);
    let mut record = SqliteBackupRecord::new(
        object_key.clone(),
        sha256,
        bytes.len() as u64,
        created_at_utc,
    );
    if let Some(mode) = journal_mode {
        record = record.with_journal_mode(mode);
    }

    // An index that cannot be read or extended fails the run before
    // anything is uploaded, so it leaves no unlisted snapshot behind.
    index::next_index(manager, index::list_backups(manager).await?, record.clone())?;

    manager.storage.put(&object_key, &bytes).await?;
    let meta_json = serde_json::to_vec(&record)
        .map_err(|error| SqliteBackupError::Io(format!("serialize backup metadata: {error}")))?;
    manager
        .storage
        .put(&metadata_key(&object_key), &meta_json)
        .await?;

    index::add(manager, record.clone()).await?;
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
