//! The backup index, `<prefix>/index.json`: snapshot records, newest first.
//!
//! One process serializes its updates of the index (read, insert, prune,
//! write) with a process-wide lock; the snapshot upload happens outside it.
//! Several processes writing one prefix are not coordinated, so a prefix has
//! one writer: one application in one environment.

use super::snapshot::{metadata_key, validate_object_key};
use super::{MAX_RETENTION_COUNT, SqliteBackupError, SqliteBackupManager, SqliteBackupRecord};
use crate::storage::StorageError;

const INDEX_FILE: &str = "index.json";
/// Largest index read or written (256 KiB).
pub(super) const MAX_INDEX_BYTES: usize = 256 * 1024;
/// Records an index keeps, newest first, whatever the retention.
pub(super) const MAX_INDEX_RECORDS: usize = MAX_RETENTION_COUNT;

/// Serializes the read-modify-write of every index in this process.
static INDEX_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn index_key(prefix: &str) -> String {
    format!("{prefix}/{INDEX_FILE}")
}

/// Whether `key` names a snapshot this prefix's backups write:
/// `<prefix>/<name>.db`, one segment below the prefix.
pub(super) fn is_own_snapshot(prefix: &str, key: &str) -> bool {
    key.strip_prefix(prefix)
        .and_then(|rest| rest.strip_prefix('/'))
        .is_some_and(|name| !name.contains('/') && name.ends_with(".db"))
        && validate_object_key(key).is_ok()
}

/// Reads the index; entries that do not name a snapshot under the prefix
/// are skipped (and logged), so they are never listed, restored or deleted.
pub(super) async fn list_backups(
    manager: &SqliteBackupManager,
) -> Result<Vec<SqliteBackupRecord>, SqliteBackupError> {
    let prefix = &manager.config.prefix;
    let bytes = match manager.storage.get(&index_key(prefix)).await {
        Ok(bytes) => bytes,
        Err(StorageError::NotFound(_)) => return Ok(Vec::new()),
        Err(error) => return Err(SqliteBackupError::Storage(error)),
    };
    if bytes.len() > MAX_INDEX_BYTES {
        return Err(SqliteBackupError::IntegrityCheckFailed(
            "backup index exceeds 256 KiB limit".to_string(),
        ));
    }
    let records: Vec<SqliteBackupRecord> = serde_json::from_slice(&bytes).map_err(|error| {
        SqliteBackupError::IntegrityCheckFailed(format!("invalid backup index: {error}"))
    })?;
    Ok(records
        .into_iter()
        .filter(|record| {
            let own = is_own_snapshot(prefix, &record.object_key);
            if !own {
                tracing::warn!(
                    object_key = ?record.object_key,
                    "backup index entry outside the configured prefix ignored"
                );
            }
            own
        })
        .collect())
}

/// The index after `record` is added: its JSON and the records retention
/// evicts. Past `MAX_INDEX_RECORDS` the oldest records leave the index but
/// not the storage, so an index without retention stays bounded.
pub(super) fn next_index(
    manager: &SqliteBackupManager,
    mut index: Vec<SqliteBackupRecord>,
    record: SqliteBackupRecord,
) -> Result<(Vec<u8>, Vec<SqliteBackupRecord>), SqliteBackupError> {
    index.insert(0, record);
    let evicted = match manager.config.retention_count {
        Some(retention) => index.split_off(retention.min(index.len())),
        None => Vec::new(),
    };
    index.truncate(MAX_INDEX_RECORDS);
    let json = serde_json::to_vec(&index)
        .map_err(|error| SqliteBackupError::Io(format!("serialize backup index: {error}")))?;
    if json.len() > MAX_INDEX_BYTES {
        return Err(SqliteBackupError::IntegrityCheckFailed(
            "backup index would exceed 256 KiB limit".to_string(),
        ));
    }
    Ok((json, evicted))
}

/// Adds the uploaded `record` to the index, then deletes what retention
/// evicted. Only the index update holds the process-wide lock.
pub(super) async fn add(
    manager: &SqliteBackupManager,
    record: SqliteBackupRecord,
) -> Result<(), SqliteBackupError> {
    let evicted = {
        let _guard = INDEX_LOCK.lock().await;
        let (json, evicted) = next_index(manager, list_backups(manager).await?, record)?;
        manager
            .storage
            .put(&index_key(&manager.config.prefix), &json)
            .await?;
        evicted
    };
    for old in evicted {
        let _ = manager.storage.delete(&old.object_key).await;
        let _ = manager.storage.delete(&metadata_key(&old.object_key)).await;
    }
    Ok(())
}
