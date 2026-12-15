//! Backup index bounds, ownership and concurrent writers (RSR-CD-06, RSR-CD-07).

use super::*;
use std::path::{Path, PathBuf};

/// `count` index records under `prefix`, newest first, named like real snapshots.
fn synthetic_index(prefix: &str, count: usize) -> Vec<SqliteBackupRecord> {
    (0..count)
        .map(|n| {
            SqliteBackupRecord::new(
                format!("{prefix}/20260101T{:06}Z-{n:08x}.db", count - n),
                "0".repeat(64),
                4096,
                "2026-01-01T00:00:00.000Z",
            )
        })
        .collect()
}

async fn source_database(root: &Path) -> PathBuf {
    let path = root.join("source.db");
    let pool = super::tests::init_sqlite_pool_at(&path).await;
    sqlx::query("CREATE TABLE t (x INTEGER)")
        .execute(&pool)
        .await
        .unwrap();
    pool.close().await;
    path
}

fn snapshot_objects(dir: &Path) -> usize {
    std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter(|e| e.file_name().to_string_lossy().ends_with(".db"))
                .count()
        })
        .unwrap_or(0)
}

#[tokio::test]
async fn index_without_retention_stays_bounded_and_readable() {
    let root = super::tests::temp_dir("index-unbounded");
    let source = source_database(&root).await;
    let storage = Storage::local(root.join("backups").to_string_lossy());
    let manager = SqliteBackupManager::new(
        storage.clone(),
        SqliteBackupConfig::new()
            .with_prefix("keep/all")
            .with_retention_count(None)
            .with_staging_dir(root.join("staging")),
    )
    .unwrap();

    // Just under 256 KiB, as about 1,270 records of unpruned backups are.
    let mut records = synthetic_index("keep/all", 1500);
    while serde_json::to_vec(&records).unwrap().len() > 256 * 1024 {
        records.pop();
    }
    storage
        .put(
            "keep/all/index.json",
            &serde_json::to_vec(&records).unwrap(),
        )
        .await
        .unwrap();

    // The oldest record leaves the index; its snapshot stays in storage.
    let oldest = records.last().unwrap().object_key.clone();
    storage.put(&oldest, b"SQLite format 3\0").await.unwrap();

    let first = manager.backup_sqlite_file(&source).await.unwrap();
    let second = manager.backup_sqlite_file(&source).await.unwrap();
    let listed = manager.list_backups().await.unwrap();
    assert_eq!(listed.len(), 256);
    assert_eq!(listed[0], second);
    assert_eq!(listed[1], first);
    assert_eq!(listed[2], records[0]);
    assert_eq!(listed[255], records[253]);
    let index = storage.get("keep/all/index.json").await.unwrap();
    assert!(index.len() <= 256 * 1024);
    // Without retention nothing is deleted, listed or not.
    assert!(storage.get(&first.object_key).await.is_ok());
    assert!(storage.get(&oldest).await.is_ok());

    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn unreadable_index_fails_before_the_snapshot_is_uploaded() {
    let root = super::tests::temp_dir("index-first");
    let source = source_database(&root).await;
    let backups = root.join("backups");
    let storage = Storage::local(backups.to_string_lossy());
    let manager = SqliteBackupManager::new(
        storage.clone(),
        SqliteBackupConfig::new()
            .with_prefix("app")
            .with_staging_dir(root.join("staging")),
    )
    .unwrap();
    storage.put("app/index.json", b"{not json").await.unwrap();

    assert!(matches!(
        manager.backup_sqlite_file(&source).await,
        Err(SqliteBackupError::IntegrityCheckFailed(_))
    ));
    assert_eq!(snapshot_objects(&backups.join("app")), 0);

    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn index_entries_outside_the_prefix_are_never_deleted_or_listed() {
    let root = super::tests::temp_dir("index-prefix");
    let source = source_database(&root).await;
    let storage = Storage::local(root.join("backups").to_string_lossy());
    let manager = SqliteBackupManager::new(
        storage.clone(),
        SqliteBackupConfig::new()
            .with_prefix("tenant/a")
            .with_retention_count(Some(1))
            .with_staging_dir(root.join("staging")),
    )
    .unwrap();

    storage.put("other/payroll.db", b"keep me").await.unwrap();
    storage
        .put("tenant/a/nested/x.db", b"keep me")
        .await
        .unwrap();
    let foreign = [
        SqliteBackupRecord::new(
            "other/payroll.db",
            "0".repeat(64),
            7,
            "2026-01-01T00:00:00Z",
        ),
        SqliteBackupRecord::new(
            "tenant/a/nested/x.db",
            "0".repeat(64),
            7,
            "2026-01-01T00:00:00Z",
        ),
    ];
    storage
        .put(
            "tenant/a/index.json",
            &serde_json::to_vec(&foreign).unwrap(),
        )
        .await
        .unwrap();

    assert!(manager.list_backups().await.unwrap().is_empty());
    let record = manager.backup_sqlite_file(&source).await.unwrap();
    assert_eq!(manager.list_backups().await.unwrap(), vec![record]);
    assert_eq!(storage.get("other/payroll.db").await.unwrap(), b"keep me");
    assert_eq!(
        storage.get("tenant/a/nested/x.db").await.unwrap(),
        b"keep me"
    );

    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_backups_in_one_process_keep_every_record() {
    let root = super::tests::temp_dir("index-concurrent");
    let source = source_database(&root).await;
    let manager = SqliteBackupManager::new(
        Storage::local(root.join("backups").to_string_lossy()),
        SqliteBackupConfig::new()
            .with_prefix("busy")
            .with_staging_dir(root.join("staging")),
    )
    .unwrap();

    let runs: Vec<_> = (0..8)
        .map(|_| {
            let manager = manager.clone();
            let source = source.clone();
            tokio::spawn(async move { manager.backup_sqlite_file(&source).await })
        })
        .collect();
    let mut keys = Vec::new();
    for run in runs {
        keys.push(run.await.unwrap().unwrap().object_key);
    }
    let mut listed: Vec<String> = manager
        .list_backups()
        .await
        .unwrap()
        .into_iter()
        .map(|record| record.object_key)
        .collect();
    listed.sort();
    keys.sort();
    assert_eq!(listed, keys);

    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn own_snapshot_keys_are_one_db_file_below_the_prefix() {
    for (key, own) in [
        ("tenant/a/20261215T010203Z-abcdef12.db", true),
        ("tenant/a/x.db", true),
        ("tenant/a/x.db.meta.json", false),
        ("tenant/a/index.json", false),
        ("tenant/a/nested/x.db", false),
        ("tenant/ab/x.db", false),
        ("tenant/a.db", false),
        ("other/x.db", false),
        ("tenant/a/", false),
        ("tenant/a/a\\b.db", false),
        ("tenant/a/line\nbreak.db", false),
    ] {
        assert_eq!(index::is_own_snapshot("tenant/a", key), own, "{key:?}");
    }
}

#[test]
fn next_index_prunes_bounds_and_checks_its_size() {
    let record = |n: usize, sha: &str| {
        SqliteBackupRecord::new(
            format!("p/20260101T000000Z-{n:08x}.db"),
            sha,
            1,
            "2026-01-01T00:00:00.000Z",
        )
    };
    let manager = |retention| {
        SqliteBackupManager::new(
            Storage::local("unused"),
            SqliteBackupConfig::new()
                .with_prefix("p")
                .with_retention_count(retention),
        )
        .unwrap()
    };

    let current: Vec<_> = (1..=3).map(|n| record(n, "a")).collect();
    let (json, evicted) =
        index::next_index(&manager(Some(2)), current.clone(), record(0, "a")).unwrap();
    let kept: Vec<SqliteBackupRecord> = serde_json::from_slice(&json).unwrap();
    assert_eq!(kept, vec![record(0, "a"), record(1, "a")]);
    assert_eq!(evicted, vec![record(2, "a"), record(3, "a")]);

    let (json, evicted) =
        index::next_index(&manager(Some(4)), current.clone(), record(0, "a")).unwrap();
    assert_eq!(
        serde_json::from_slice::<Vec<SqliteBackupRecord>>(&json)
            .unwrap()
            .len(),
        4
    );
    assert!(evicted.is_empty());

    let many: Vec<_> = (1..=300).map(|n| record(n, "a")).collect();
    let (json, evicted) = index::next_index(&manager(None), many, record(0, "a")).unwrap();
    let kept: Vec<SqliteBackupRecord> = serde_json::from_slice(&json).unwrap();
    assert_eq!(kept.len(), 256);
    assert_eq!(kept[255], record(255, "a"));
    assert!(evicted.is_empty());

    // Exactly 256 KiB is written; one byte more is refused.
    let size = |sha_len: usize| {
        let (json, _) = index::next_index(
            &manager(None),
            vec![record(1, &"f".repeat(sha_len))],
            record(0, "a"),
        )
        .map_err(|_| ())
        .unwrap_or_default();
        json.len()
    };
    let base = size(0);
    let exact = 256 * 1024 - base;
    assert_eq!(size(exact), 256 * 1024);
    assert!(matches!(
        index::next_index(
            &manager(None),
            vec![record(1, &"f".repeat(exact + 1))],
            record(0, "a")
        ),
        Err(SqliteBackupError::IntegrityCheckFailed(_))
    ));
}
