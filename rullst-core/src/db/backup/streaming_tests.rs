//! Streamed snapshots (#995): bounded buffers whatever the database size,
//! consistency under concurrent writes, and snapshots written by
//! 13.1.0-rc.1. Cancelled backups and restores are in `cancel_tests`.

use super::*;
use crate::storage::stream::StreamPolicy;
use sqlx::Connection as _;
use sqlx::sqlite::{SqliteConnectOptions, SqliteConnection, SqliteJournalMode, SqlitePoolOptions};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

pub(super) const CHUNK: usize = 4096;

pub(super) fn manager(root: &Path, max_bytes: usize) -> SqliteBackupManager {
    manager_with_chunk(root, max_bytes, CHUNK)
}

pub(super) fn manager_with_chunk(
    root: &Path,
    max_bytes: usize,
    chunk: usize,
) -> SqliteBackupManager {
    let mut config = SqliteBackupConfig::new()
        .with_staging_dir(root.join("staging"))
        .with_max_backup_bytes(max_bytes);
    config.stream = StreamPolicy {
        chunk_bytes: chunk,
        ..StreamPolicy::default()
    };
    SqliteBackupManager::new(
        Storage::local(root.join("backups").to_string_lossy()),
        config,
    )
    .unwrap()
}

pub(super) async fn open(path: &Path) -> SqliteConnection {
    SqliteConnection::connect_with(
        &SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true),
    )
    .await
    .unwrap()
}

pub(super) async fn scalar(path: &Path, sql: &str) -> i64 {
    let mut conn = open(path).await;
    let value = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .fetch_one(&mut conn)
        .await
        .unwrap();
    conn.close().await.unwrap();
    value
}

/// A WAL database of about `blocks` × 8 KiB, closed.
pub(super) async fn database(path: &Path, blocks: u32) {
    let mut conn = open(path).await;
    for statement in [
        "PRAGMA journal_mode = WAL".to_string(),
        "CREATE TABLE blobs (id INTEGER PRIMARY KEY, data BLOB NOT NULL)".to_string(),
        format!(
            "WITH RECURSIVE n(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM n WHERE x < {blocks}) \
             INSERT INTO blobs (data) SELECT randomblob(8192) FROM n"
        ),
    ] {
        sqlx::query(sqlx::AssertSqlSafe(statement))
            .execute(&mut conn)
            .await
            .unwrap();
    }
    conn.close().await.unwrap();
}

pub(super) fn names(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default()
}

/// Waits until no name in `dir` starts with `prefix` (a cancelled job's
/// blocking thread finishes after its future is dropped).
pub(super) async fn settle(dir: &Path, prefix: &str) -> Vec<String> {
    for _ in 0..500 {
        let left: Vec<String> = names(dir)
            .into_iter()
            .filter(|name| name.starts_with(prefix))
            .collect();
        if left.is_empty() {
            return left;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    names(dir)
        .into_iter()
        .filter(|name| name.starts_with(prefix))
        .collect()
}

/// The snapshot is hundreds of times the buffer, and neither the backup nor
/// the restore holds more than one buffer of it: memory does not grow with
/// the database, which is how a database above the 256 MiB that 13.1.0-rc.1
/// allowed is backed up without that much memory.
#[tokio::test]
async fn backup_and_restore_hold_one_buffer_whatever_the_database_size() {
    let root = super::tests::temp_dir("stream-bounded");
    let source = root.join("app.db");
    database(&source, 256).await;
    let manager = manager(&root, 4 * 1024 * 1024);

    let (record, backup_buffer) = snapshot::backup_sqlite_file(&manager, &source)
        .await
        .unwrap();
    assert!(record.size_bytes > 2 * 1024 * 1024, "{}", record.size_bytes);
    assert!(record.size_bytes / CHUNK as u64 > 500);
    assert_eq!(backup_buffer, CHUNK);

    let target = root.join("restored.db");
    let (report, restore_buffer) = restore::restore(
        &manager,
        &record.object_key,
        &target,
        &SqliteRestoreOptions::new(),
    )
    .await
    .unwrap();
    assert!(restore_buffer <= CHUNK, "{restore_buffer}");
    assert_eq!(report.sha256, record.sha256);
    assert_eq!(report.size_bytes, record.size_bytes);
    assert_eq!(scalar(&target, "SELECT COUNT(*) FROM blobs").await, 256);
    assert_eq!(
        scalar(&target, "SELECT SUM(length(data)) FROM blobs").await,
        256 * 8192
    );
    // Nothing staged is left beside the database or in the staging directory.
    assert!(
        names(&root)
            .iter()
            .all(|name| !name.starts_with(".rullst-restore-")),
        "{:?}",
        names(&root)
    );
    assert!(names(&root.join("staging")).is_empty());
    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn the_size_limit_is_checked_before_the_copy_is_written() {
    let root = super::tests::temp_dir("stream-preflight");
    let source = root.join("app.db");
    database(&source, 64).await;
    let manager = manager(&root, 64 * 1024);
    let error = manager.backup_sqlite_file(&source).await.unwrap_err();
    assert!(
        matches!(error, SqliteBackupError::SizeLimit { actual_bytes, max_bytes: 65_536 } if actual_bytes > 512 * 1024),
        "{error:?}"
    );
    assert!(names(&root.join("staging")).is_empty());
    assert!(names(&root.join("backups")).is_empty());
    let _ = std::fs::remove_dir_all(root);
}

/// `VACUUM INTO` copies the database inside one read transaction, so a
/// snapshot taken while transactions commit holds each one whole or not at
/// all, however slowly the copy is then hashed and uploaded.
#[tokio::test]
async fn a_streamed_snapshot_of_a_database_being_written_is_consistent() {
    let root = super::tests::temp_dir("stream-concurrent");
    let manager = manager(&root, 64 * 1024 * 1024);
    let source = root.join("busy.db");
    let pool = SqlitePoolOptions::new()
        .max_connections(2)
        .connect_with(
            SqliteConnectOptions::new()
                .filename(&source)
                .create_if_missing(true)
                .journal_mode(SqliteJournalMode::Wal),
        )
        .await
        .unwrap();
    for statement in [
        "CREATE TABLE debits (id INTEGER PRIMARY KEY, pad BLOB)",
        "CREATE TABLE credits (id INTEGER PRIMARY KEY)",
        "WITH RECURSIVE n(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM n WHERE x < 300) \
         INSERT INTO debits (pad) SELECT randomblob(4096) FROM n",
        "INSERT INTO credits (id) SELECT id FROM debits",
    ] {
        sqlx::query(sqlx::AssertSqlSafe(statement))
            .execute(&pool)
            .await
            .unwrap();
    }

    let stop = Arc::new(AtomicBool::new(false));
    let committed = Arc::new(AtomicU64::new(0));
    let writer = {
        let (pool, stop, committed) = (pool.clone(), stop.clone(), committed.clone());
        tokio::spawn(async move {
            while !stop.load(Ordering::SeqCst) {
                let mut tx = pool.begin().await.unwrap();
                let id = sqlx::query("INSERT INTO debits (pad) VALUES (randomblob(512))")
                    .execute(&mut *tx)
                    .await
                    .unwrap()
                    .last_insert_rowid();
                sqlx::query("INSERT INTO credits (id) VALUES (?)")
                    .bind(id)
                    .execute(&mut *tx)
                    .await
                    .unwrap();
                tx.commit().await.unwrap();
                committed.fetch_add(1, Ordering::SeqCst);
                tokio::task::yield_now().await;
            }
        })
    };
    let mut records = Vec::new();
    for _ in 0..3 {
        let before = committed.load(Ordering::SeqCst);
        while committed.load(Ordering::SeqCst) < before + 3 {
            tokio::task::yield_now().await;
        }
        records.push(manager.backup_sqlite_file(&source).await.unwrap());
    }
    stop.store(true, Ordering::SeqCst);
    writer.await.unwrap();
    pool.close().await;

    let mut previous = 0;
    for (index, record) in records.iter().enumerate() {
        let restored = root.join(format!("restored-{index}.db"));
        manager
            .restore_key(&record.object_key, &restored, &SqliteRestoreOptions::new())
            .await
            .unwrap();
        let debits = scalar(&restored, "SELECT COUNT(*) FROM debits").await;
        assert_eq!(
            debits,
            scalar(&restored, "SELECT COUNT(*) FROM credits").await
        );
        assert_eq!(
            scalar(
                &restored,
                "SELECT COUNT(*) FROM debits d LEFT JOIN credits c ON c.id = d.id WHERE c.id IS NULL"
            )
            .await,
            0
        );
        assert!(debits > previous, "{debits} after {previous}");
        previous = debits;
    }
    let _ = std::fs::remove_dir_all(root);
}

/// The metadata 13.1.0-rc.1 wrote (no `journal_mode`) still restores, and
/// the metadata written now still parses as the record 13.1.0-rc.1 reads.
#[tokio::test]
async fn snapshots_and_records_stay_compatible_with_13_1_0_rc_1() {
    #[derive(serde::Deserialize)]
    #[allow(dead_code)]
    struct Rc1Record {
        object_key: String,
        sha256: String,
        size_bytes: u64,
        created_at_utc: String,
    }

    let root = super::tests::temp_dir("stream-rc1");
    let source = root.join("app.db");
    database(&source, 16).await;
    let manager = manager(&root, 64 * 1024 * 1024);

    // An rc.1 snapshot: the file, its metadata and the index, as rc.1 wrote them.
    let bytes = {
        let copy = root.join("copy.db");
        let mut conn = open(&source).await;
        sqlx::query("VACUUM INTO ?")
            .bind(copy.to_string_lossy().into_owned())
            .execute(&mut conn)
            .await
            .unwrap();
        conn.close().await.unwrap();
        std::fs::read(copy).unwrap()
    };
    let key = "backups/sqlite/20261217T120000Z-0123abcd.db";
    let meta = format!(
        r#"{{"object_key":"{key}","sha256":"{}","size_bytes":{},"created_at_utc":"2026-12-17T12:00:00.000Z"}}"#,
        snapshot::sha256_hex(&bytes),
        bytes.len()
    );
    manager.storage().put(key, &bytes).await.unwrap();
    manager
        .storage()
        .put(&format!("{key}.meta.json"), meta.as_bytes())
        .await
        .unwrap();
    manager
        .storage()
        .put("backups/sqlite/index.json", format!("[{meta}]").as_bytes())
        .await
        .unwrap();

    let target = root.join("restored.db");
    let report = manager
        .restore_latest(&target, &SqliteRestoreOptions::new())
        .await
        .unwrap();
    assert_eq!(report.object_key, key);
    assert_eq!(scalar(&target, "SELECT COUNT(*) FROM blobs").await, 16);

    // A record written now: the extra `journal_mode` field is ignored by rc.1.
    let record = manager.backup_sqlite_file(&source).await.unwrap();
    let written = manager
        .storage()
        .get(&format!("{}.meta.json", record.object_key))
        .await
        .unwrap();
    let parsed: Rc1Record = serde_json::from_slice(&written).unwrap();
    assert_eq!(parsed.object_key, record.object_key);
    assert_eq!(parsed.size_bytes, record.size_bytes);
    let index = manager
        .storage()
        .get("backups/sqlite/index.json")
        .await
        .unwrap();
    let listed: Vec<Rc1Record> = serde_json::from_slice(&index).unwrap();
    assert_eq!(listed.len(), 2);
    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn the_pages_in_use_may_reach_the_limit_but_not_exceed_it() {
    let root = super::tests::temp_dir("stream-preflight-boundary");
    let manager = manager(&root, 1000);
    let staging = staging::create(Some(&root.join("staging"))).await.unwrap();
    assert!(snapshot::preflight(&manager, &staging, 1000).is_ok());
    assert!(matches!(
        snapshot::preflight(&manager, &staging, 1001),
        Err(SqliteBackupError::SizeLimit {
            actual_bytes: 1001,
            max_bytes: 1000
        })
    ));
    drop(staging);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_restore_needs_room_for_the_snapshot_and_the_kept_copy() {
    let root: PathBuf = super::tests::temp_dir("stream-space");
    let error =
        SqliteBackupError::from_stream(crate::storage::stream::StreamError::InsufficientSpace {
            path: root.clone(),
            needed: 10,
            available: 3,
        });
    assert!(matches!(
        &error,
        SqliteBackupError::InsufficientSpace {
            needed_bytes: 10,
            available_bytes: 3,
            ..
        }
    ));
    assert!(error.to_string().contains("not enough disk space"));
    let _ = std::fs::remove_dir_all(root);
}
