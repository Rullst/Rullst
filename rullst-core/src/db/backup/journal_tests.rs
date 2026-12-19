//! Journal mode kept across a backup and a restore (#1016), the rollback-journal
//! in-use rule, and snapshots of a database being written (#995).

use super::*;
use sqlx::Connection as _;
use sqlx::sqlite::{SqliteConnectOptions, SqliteConnection, SqliteJournalMode, SqlitePoolOptions};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

async fn open(path: &Path) -> SqliteConnection {
    SqliteConnection::connect_with(
        &SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true),
    )
    .await
    .unwrap()
}

async fn run(conn: &mut SqliteConnection, statements: &[&str]) {
    for statement in statements {
        sqlx::query(sqlx::AssertSqlSafe(*statement))
            .execute(&mut *conn)
            .await
            .unwrap();
    }
}

async fn scalar_i64(path: &Path, sql: &str) -> i64 {
    let mut conn = open(path).await;
    let value = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .fetch_one(&mut conn)
        .await
        .unwrap();
    conn.close().await.unwrap();
    value
}

/// The mode the file records (read without opening it, which could change it).
fn header_mode(path: &Path) -> journal::FileMode {
    let bytes = std::fs::read(path).unwrap();
    journal::mode_of_header(&bytes[..bytes.len().min(20)])
}

/// What `PRAGMA journal_mode` reports when the file is opened.
async fn opened_mode(path: &Path) -> String {
    let mut conn = open(path).await;
    let mode = sqlx::query_scalar("PRAGMA journal_mode")
        .fetch_one(&mut conn)
        .await
        .unwrap();
    conn.close().await.unwrap();
    mode
}

fn sidecar(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

fn manager(root: &Path) -> SqliteBackupManager {
    SqliteBackupManager::new(
        Storage::local(root.join("backups").to_string_lossy()),
        SqliteBackupConfig::new().with_staging_dir(root.join("staging")),
    )
    .unwrap()
}

fn force() -> SqliteRestoreOptions {
    SqliteRestoreOptions::new().with_overwrite_existing(true)
}

/// A database with `rows` rows in `items`, closed, in the given mode.
async fn database(path: &Path, wal: bool, rows: i64) {
    let mut conn = open(path).await;
    let mode = if wal {
        "PRAGMA journal_mode = WAL"
    } else {
        "PRAGMA journal_mode = DELETE"
    };
    run(
        &mut conn,
        &[
            mode,
            "CREATE TABLE items (id INTEGER PRIMARY KEY, name TEXT)",
        ],
    )
    .await;
    for id in 0..rows {
        sqlx::query("INSERT INTO items (id, name) VALUES (?, ?)")
            .bind(id)
            .bind(format!("item-{id}"))
            .execute(&mut conn)
            .await
            .unwrap();
    }
    conn.close().await.unwrap();
}

#[tokio::test]
async fn a_wal_database_is_restored_in_wal_mode_with_every_row() {
    let root = super::tests::temp_dir("journal-wal");
    let manager = manager(&root);
    let source = root.join("source.db");
    database(&source, true, 50).await;

    let record = manager.backup_sqlite_file(&source).await.unwrap();
    assert_eq!(record.journal_mode.as_deref(), Some("wal"));
    assert_eq!(manager.list_backups().await.unwrap()[0], record);

    // Into a new file, and over a stopped application's WAL database.
    let fresh = root.join("fresh.db");
    let existing = root.join("existing.db");
    database(&existing, true, 1).await;
    for target in [&fresh, &existing] {
        manager
            .restore_key(&record.object_key, target, &force())
            .await
            .unwrap();
        assert_eq!(header_mode(target), journal::FileMode::Wal);
        assert_eq!(opened_mode(target).await, "wal");
        assert_eq!(scalar_i64(target, "SELECT COUNT(*) FROM items").await, 50);
        assert_eq!(
            scalar_i64(
                target,
                "SELECT COUNT(*) FROM items WHERE name = 'item-' || id"
            )
            .await,
            50
        );
    }
    // The staged file's own `-wal` and `-shm` were never left behind.
    let leftovers: Vec<String> = std::fs::read_dir(&root)
        .unwrap()
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with(".rullst-restore-"))
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn a_rollback_journal_snapshot_is_not_switched_to_wal() {
    let root = super::tests::temp_dir("journal-delete");
    let manager = manager(&root);
    let source = root.join("source.db");
    database(&source, false, 3).await;
    let record = manager.backup_sqlite_file(&source).await.unwrap();
    assert_eq!(record.journal_mode.as_deref(), Some("delete"));

    // The recorded mode wins over the mode of the database replaced.
    let target = root.join("target.db");
    database(&target, true, 1).await;
    manager
        .restore_key(&record.object_key, &target, &force())
        .await
        .unwrap();
    assert_eq!(header_mode(&target), journal::FileMode::Rollback);
    assert_eq!(scalar_i64(&target, "SELECT COUNT(*) FROM items").await, 3);
    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn without_a_recorded_mode_the_replaced_database_mode_is_kept() {
    let root = super::tests::temp_dir("journal-unrecorded");
    let manager = manager(&root);
    let source = root.join("source.db");
    database(&source, false, 2).await;
    let record = manager.backup_sqlite_file(&source).await.unwrap();
    // A restore pinned to a digest reads no metadata, as with a snapshot
    // taken before the mode was recorded.
    let pinned = force().with_expected_sha256(record.sha256.clone());

    let wal_target = root.join("wal.db");
    database(&wal_target, true, 1).await;
    manager
        .restore_key(&record.object_key, &wal_target, &pinned)
        .await
        .unwrap();
    assert_eq!(header_mode(&wal_target), journal::FileMode::Wal);
    assert_eq!(
        scalar_i64(&wal_target, "SELECT COUNT(*) FROM items").await,
        2
    );

    let fresh = root.join("fresh.db");
    manager
        .restore_key(&record.object_key, &fresh, &pinned)
        .await
        .unwrap();
    assert_eq!(header_mode(&fresh), journal::FileMode::Rollback);
    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn a_rollback_journal_target_needs_the_application_stopped() {
    let root = super::tests::temp_dir("journal-in-use");
    let manager = manager(&root);
    let source = root.join("source.db");
    database(&source, true, 4).await;
    let record = manager.backup_sqlite_file(&source).await.unwrap();

    // An idle connection in rollback-journal mode holds no lock.
    let target = root.join("running.db");
    database(&target, false, 1).await;
    let mut app = open(&target).await;
    let empty = root.join("empty.db");
    std::fs::write(&empty, b"").unwrap();
    for path in [&target, &empty] {
        let before = std::fs::read(path).unwrap();
        let result = manager
            .restore_key(&record.object_key, path, &force())
            .await;
        assert!(
            matches!(result, Err(SqliteBackupError::InUseUnknown(ref p)) if p == &path.to_string_lossy()),
            "{result:?}"
        );
        assert_eq!(std::fs::read(path).unwrap(), before);
    }
    let rows: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM items")
        .fetch_one(&mut app)
        .await
        .unwrap();
    assert_eq!(rows, 1);
    app.close().await.unwrap();

    let stopped = force().with_application_stopped(true);
    for path in [&target, &empty] {
        manager
            .restore_key(&record.object_key, path, &stopped)
            .await
            .unwrap();
        assert_eq!(scalar_i64(path, "SELECT COUNT(*) FROM items").await, 4);
        assert_eq!(header_mode(path), journal::FileMode::Wal);
    }
    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn a_failed_restore_leaves_the_database_and_its_wal() {
    let root = super::tests::temp_dir("journal-fails");
    let manager = manager(&root);

    // A crashed application's WAL database: committed rows only in `-wal`.
    let live = root.join("live.db");
    let mut conn = open(&live).await;
    run(
        &mut conn,
        &[
            "PRAGMA journal_mode = WAL",
            "PRAGMA wal_autocheckpoint = 0",
            "CREATE TABLE orders (id INTEGER PRIMARY KEY)",
            "INSERT INTO orders (id) VALUES (1), (2)",
        ],
    )
    .await;
    let target = root.join("app.db");
    std::fs::copy(&live, &target).unwrap();
    std::fs::copy(sidecar(&live, "-wal"), sidecar(&target, "-wal")).unwrap();
    conn.close().await.unwrap();
    let before = (
        std::fs::read(&target).unwrap(),
        std::fs::read(sidecar(&target, "-wal")).unwrap(),
    );

    // A snapshot whose checksum matches but whose pages are damaged fails
    // after it was staged next to the target.
    let mut damaged = snapshot::SQLITE_MAGIC.to_vec();
    damaged.extend_from_slice(&[0x10, 0x00, 1, 1]);
    damaged.resize(8192, 0xA5);
    let key = "backups/sqlite/damaged.db";
    manager.storage().put(key, &damaged).await.unwrap();
    let options = force().with_expected_sha256(snapshot::sha256_hex(&damaged));
    let result = manager.restore_key(key, &target, &options).await;
    assert!(
        matches!(result, Err(SqliteBackupError::IntegrityCheckFailed(_))),
        "{result:?}"
    );

    assert_eq!(std::fs::read(&target).unwrap(), before.0);
    assert_eq!(std::fs::read(sidecar(&target, "-wal")).unwrap(), before.1);
    let names: Vec<String> = std::fs::read_dir(&root)
        .unwrap()
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with(".rullst-restore-") || name.contains("pre-restore"))
        .collect();
    assert!(names.is_empty(), "{names:?}");
    assert_eq!(scalar_i64(&target, "SELECT COUNT(*) FROM orders").await, 2);
    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn a_snapshot_taken_while_the_application_writes_is_consistent() {
    let root = super::tests::temp_dir("journal-concurrent");
    let manager = manager(&root);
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
        "WITH RECURSIVE n(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM n WHERE x < 1000) \
         INSERT INTO debits (pad) SELECT randomblob(4096) FROM n",
        "INSERT INTO credits (id) SELECT id FROM debits",
    ] {
        sqlx::query(sqlx::AssertSqlSafe(statement))
            .execute(&pool)
            .await
            .unwrap();
    }

    // Each transaction adds one debit and one credit.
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
    while committed.load(Ordering::SeqCst) < 5 {
        tokio::task::yield_now().await;
    }
    let record = manager.backup_sqlite_file(&source).await.unwrap();
    let during = committed.load(Ordering::SeqCst);
    stop.store(true, Ordering::SeqCst);
    writer.await.unwrap();
    pool.close().await;
    assert!(during >= 5);

    let restored = root.join("restored.db");
    manager
        .restore_key(&record.object_key, &restored, &SqliteRestoreOptions::new())
        .await
        .unwrap();
    let debits = scalar_i64(&restored, "SELECT COUNT(*) FROM debits").await;
    let credits = scalar_i64(&restored, "SELECT COUNT(*) FROM credits").await;
    assert_eq!(debits, credits);
    assert!(debits >= 1005, "{debits}");
    assert_eq!(
        scalar_i64(
            &restored,
            "SELECT COUNT(*) FROM debits d LEFT JOIN credits c ON c.id = d.id WHERE c.id IS NULL"
        )
        .await,
        0
    );
    assert_eq!(header_mode(&restored), journal::FileMode::Wal);
    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn a_larger_wal_database_round_trips() {
    let root = super::tests::temp_dir("journal-large");
    let manager = manager(&root);
    let source = root.join("large.db");
    let mut conn = open(&source).await;
    run(
        &mut conn,
        &[
            "PRAGMA journal_mode = WAL",
            "CREATE TABLE blobs (id INTEGER PRIMARY KEY, data BLOB NOT NULL)",
            "WITH RECURSIVE n(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM n WHERE x < 256) \
             INSERT INTO blobs (data) SELECT randomblob(65536) FROM n",
        ],
    )
    .await;
    let expected: String = sqlx::query_scalar(
        "SELECT group_concat(hex(substr(data, 1, 8)), ',') FROM (SELECT data FROM blobs ORDER BY id)",
    )
    .fetch_one(&mut conn)
    .await
    .unwrap();
    conn.close().await.unwrap();

    let record = manager.backup_sqlite_file(&source).await.unwrap();
    assert!(
        record.size_bytes > 16 * 1024 * 1024,
        "{}",
        record.size_bytes
    );
    let target = root.join("restored.db");
    let report = manager
        .restore_key(&record.object_key, &target, &SqliteRestoreOptions::new())
        .await
        .unwrap();
    assert_eq!(report.sha256, record.sha256);
    assert_eq!(report.size_bytes, record.size_bytes);
    assert_eq!(header_mode(&target), journal::FileMode::Wal);
    let mut conn = open(&target).await;
    let restored: String = sqlx::query_scalar(
        "SELECT group_concat(hex(substr(data, 1, 8)), ',') FROM (SELECT data FROM blobs ORDER BY id)",
    )
    .fetch_one(&mut conn)
    .await
    .unwrap();
    let total: i64 = sqlx::query_scalar("SELECT SUM(length(data)) FROM blobs")
        .fetch_one(&mut conn)
        .await
        .unwrap();
    conn.close().await.unwrap();
    assert_eq!(restored, expected);
    assert_eq!(total, 256 * 65536);
    let _ = std::fs::remove_dir_all(root);
}
