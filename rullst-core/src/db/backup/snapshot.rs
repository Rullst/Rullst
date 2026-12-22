use super::index;
use super::staging::{self, StagingDir};
use super::{SqliteBackupError, SqliteBackupManager, SqliteBackupRecord};
use crate::storage::stream::{self, space};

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

#[cfg(test)]
pub(super) fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::Digest as _;
    let digest: [u8; 32] = sha2::Sha256::digest(bytes).into();
    stream::hex(&digest)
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

/// Reads the journal mode and the size of the pages in use, checks them
/// ([`preflight`]) and writes the snapshot, all on the connection `$conn`
/// (a `&mut` to any SQLx connection; `RullstPool`'s type depends on the
/// enabled drivers). Evaluates to the journal mode.
///
/// The pages in use, `(page_count - freelist_count) * page_size`, are about
/// what `VACUUM INTO` writes (it can write less, packing pages that are
/// partly empty).
macro_rules! vacuum_into {
    ($manager:expr, $conn:expr, $staging:expr, $snapshot_path:expr) => {{
        let database = |error: sqlx::Error| SqliteBackupError::Database(error.to_string());
        let journal_mode: String = sqlx::query_scalar("PRAGMA journal_mode")
            .fetch_one(&mut *$conn)
            .await
            .map_err(database)?;
        let mut pages = [0_i64; 3];
        for (value, pragma) in pages.iter_mut().zip([
            "PRAGMA page_count",
            "PRAGMA freelist_count",
            "PRAGMA page_size",
        ]) {
            *value = sqlx::query_scalar(pragma)
                .fetch_one(&mut *$conn)
                .await
                .map_err(database)?;
        }
        let [count, free, size] = pages.map(|value| u64::try_from(value).unwrap_or(0));
        preflight(
            $manager,
            $staging,
            count.saturating_sub(free).saturating_mul(size),
        )?;
        sqlx::query("VACUUM INTO ?")
            .bind($snapshot_path)
            .execute(&mut *$conn)
            .await
            .map_err(database)?;
        Ok::<String, SqliteBackupError>(journal_mode)
    }};
}

/// Refuses a snapshot whose pages in use exceed the size limit, or that the
/// staging directory has no room for, before `VACUUM INTO` writes anything.
pub(super) fn preflight(
    manager: &SqliteBackupManager,
    staging: &StagingDir,
    estimate: u64,
) -> Result<(), SqliteBackupError> {
    let max_bytes = manager.config.max_backup_bytes;
    if estimate > u64::try_from(max_bytes).unwrap_or(u64::MAX) {
        return Err(SqliteBackupError::SizeLimit {
            actual_bytes: estimate,
            max_bytes,
        });
    }
    space::ensure_room(staging.dir(), estimate).map_err(SqliteBackupError::from_stream)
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
    let mut conn = pool
        .acquire()
        .await
        .map_err(|error| SqliteBackupError::Database(error.to_string()))?;
    let journal_mode = (async { vacuum_into!(manager, conn, &staging, &snapshot_path) }).await?;
    drop(conn);

    finalize_snapshot(
        manager,
        staging.snapshot_path(),
        staging.id(),
        Some(journal_mode),
    )
    .await
}

/// A backup of the database file at `db_path`, with the largest buffer the
/// hashing and upload held.
#[cfg(any(
    feature = "drivers-all",
    feature = "strict-sqlite",
    feature = "queue-sqlite"
))]
pub(crate) async fn backup_sqlite_file(
    manager: &SqliteBackupManager,
    db_path: &std::path::Path,
) -> Result<(SqliteBackupRecord, usize), SqliteBackupError> {
    use sqlx::Connection as _;

    let (staging, snapshot_path) = prepare_staging(manager).await?;
    let options = sqlx::sqlite::SqliteConnectOptions::new().filename(db_path);
    let mut conn = sqlx::sqlite::SqliteConnection::connect_with(&options)
        .await
        .map_err(|error| SqliteBackupError::Database(error.to_string()))?;
    let result = (async { vacuum_into!(manager, (&mut conn), &staging, &snapshot_path) }).await;
    let _ = conn.close().await;
    let journal_mode = result?;

    finalize(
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
    finalize(manager, staged_path, id, journal_mode)
        .await
        .map(|(record, _)| record)
}

/// Hashes the staged snapshot and uploads it, both streamed with
/// `chunk_bytes` buffers, then writes its metadata and updates the index.
/// Returns the record and the largest buffer held.
pub(super) async fn finalize(
    manager: &SqliteBackupManager,
    staged_path: &std::path::Path,
    id: &str,
    journal_mode: Option<String>,
) -> Result<(SqliteBackupRecord, usize), SqliteBackupError> {
    // Checked from the file's size, before the snapshot is read.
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
    let policy = manager.config.stream;
    manager.storage.check_upload_size(staged_bytes, &policy)?;
    let hashed = stream::hash_file(staged_path, policy)
        .await
        .map_err(SqliteBackupError::from_stream)?;
    if !hashed.head.starts_with(SQLITE_MAGIC) {
        return Err(SqliteBackupError::IntegrityCheckFailed(
            "VACUUM INTO output does not begin with SQLite format 3 header".to_string(),
        ));
    }

    let now = jiff::Timestamp::now();
    let created_at_utc = crate::rfc3339::format_utc(now, crate::rfc3339::Fraction::Millis);
    let compact_stamp = compact_utc_stamp(&created_at_utc);
    let short_id = id.get(..8).unwrap_or(id);
    let object_key = format!("{}/{compact_stamp}-{short_id}.db", manager.config.prefix);
    let mut record = SqliteBackupRecord::new(
        object_key.clone(),
        stream::hex(&hashed.sha256),
        hashed.len,
        created_at_utc,
    );
    if let Some(mode) = journal_mode {
        record = record.with_journal_mode(mode);
    }

    // An index that cannot be read or extended fails the run before
    // anything is uploaded, so it leaves no unlisted snapshot behind.
    index::next_index(manager, index::list_backups(manager).await?, record.clone())?;

    // The snapshot object is complete before its metadata exists: a restore
    // that requires a checksum refuses an object without one.
    let upload_buffer = manager
        .storage
        .put_file(&object_key, &hashed, &policy)
        .await
        .map_err(SqliteBackupError::from_stream)?;
    let meta_json = serde_json::to_vec(&record)
        .map_err(|error| SqliteBackupError::Io(format!("serialize backup metadata: {error}")))?;
    manager
        .storage
        .put(&metadata_key(&object_key), &meta_json)
        .await?;

    index::add(manager, record.clone()).await?;
    Ok((record, hashed.largest_buffer.max(upload_buffer)))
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
