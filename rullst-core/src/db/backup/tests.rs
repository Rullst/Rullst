use super::*;
use crate::config::Environment;
use crate::scheduler::Scheduler;
#[cfg(any(
    feature = "strict-sqlite",
    feature = "drivers-all",
    feature = "queue-sqlite"
))]
use sqlx::{ConnectOptions as _, Connection as _, Row as _, sqlite::SqliteConnectOptions};
use std::collections::HashMap;
#[cfg(any(
    feature = "strict-sqlite",
    feature = "drivers-all",
    feature = "queue-sqlite"
))]
use std::path::Path;
use std::path::PathBuf;

pub(super) fn temp_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rullst-backup-{label}-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[cfg(any(
    feature = "strict-sqlite",
    feature = "drivers-all",
    feature = "queue-sqlite"
))]
pub(super) async fn init_sqlite_pool_at(db_path: &Path) -> sqlx::SqlitePool {
    let options = SqliteConnectOptions::new()
        .filename(db_path)
        .create_if_missing(true);
    sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(2)
        .connect_with(options)
        .await
        .unwrap()
}

#[cfg(any(
    feature = "strict-sqlite",
    feature = "drivers-all",
    feature = "queue-sqlite"
))]
#[tokio::test]
async fn online_vacuum_into_backup_captures_wal_and_restores_cleanly() {
    let root = temp_dir("online-wal");
    let db_path = root.join("app.db");
    let backup_dir = root.join("backups");
    let staging_dir = root.join("staging");
    let restored_path = root.join("nested/sub/restored.db");

    let pool = init_sqlite_pool_at(&db_path).await;
    sqlx::query("PRAGMA journal_mode = WAL")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("CREATE TABLE items (id INTEGER PRIMARY KEY, name TEXT NOT NULL)")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO items (id, name) VALUES (1, 'alpha'), (2, 'beta')")
        .execute(&pool)
        .await
        .unwrap();

    let manager = SqliteBackupManager::new(
        Storage::local(backup_dir.to_string_lossy()),
        SqliteBackupConfig::new()
            .with_prefix("prod/db")
            .with_staging_dir(&staging_dir),
    )
    .unwrap();

    let record = manager.backup_sqlite_file(&db_path).await.unwrap();
    assert!(record.object_key.starts_with("prod/db/"));
    assert_eq!(record.sha256.len(), 64);
    assert!(record.size_bytes >= 16);
    assert!(record.created_at_utc.ends_with('Z'));
    assert_eq!(std::fs::read_dir(&staging_dir).unwrap().count(), 0);
    assert!(backup_dir.join("prod/db/index.json").exists());
    assert!(
        backup_dir
            .join(format!("{}.meta.json", record.object_key))
            .exists()
    );

    // Listed newest-first
    let listed = manager.list_backups().await.unwrap();
    assert_eq!(listed, vec![record.clone()]);

    pool.close().await;

    let report = manager
        .restore_latest(&restored_path, &SqliteRestoreOptions::new())
        .await
        .unwrap();
    assert_eq!(report.object_key, record.object_key);
    assert_eq!(report.sha256, record.sha256);
    assert_eq!(report.size_bytes, record.size_bytes);
    assert_eq!(report.previous_backup_path, None);

    // Query the restored DB independently
    let mut conn = SqliteConnectOptions::new()
        .filename(&restored_path)
        .read_only(true)
        .connect()
        .await
        .unwrap();
    let rows = sqlx::query("SELECT id, name FROM items ORDER BY id")
        .fetch_all(&mut conn)
        .await
        .unwrap();
    let _ = conn.close().await;
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].get::<i64, _>(0), 1);
    assert_eq!(rows[0].get::<String, _>(1), "alpha");
    assert_eq!(rows[1].get::<String, _>(1), "beta");

    let _ = std::fs::remove_dir_all(root);
}

#[cfg(any(
    feature = "strict-sqlite",
    feature = "drivers-all",
    feature = "queue-sqlite"
))]
#[tokio::test]
async fn restore_respects_overwrite_guard_removes_stale_wal_and_preserves_previous() {
    let root = temp_dir("overwrite");
    let src_db = root.join("src.db");
    let target_db = root.join("target.db");
    let backup_dir = root.join("backups");

    let pool = init_sqlite_pool_at(&src_db).await;
    sqlx::query("CREATE TABLE notes (body TEXT NOT NULL)")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO notes (body) VALUES ('from-backup')")
        .execute(&pool)
        .await
        .unwrap();

    let manager = SqliteBackupManager::new(
        Storage::local(backup_dir.to_string_lossy()),
        SqliteBackupConfig::new().with_staging_dir(root.join("staging")),
    )
    .unwrap();
    let record = manager.backup_sqlite_file(&src_db).await.unwrap();
    pool.close().await;

    // Seed existing target DB + stale WAL/SHM/journal files
    std::fs::write(&target_db, b"SQLite format 3\0old-db-content").unwrap();
    let wal_path = root.join("target.db-wal");
    let shm_path = root.join("target.db-shm");
    let journal_path = root.join("target.db-journal");
    std::fs::write(&wal_path, b"stale-wal").unwrap();
    std::fs::write(&shm_path, b"stale-shm").unwrap();
    std::fs::write(&journal_path, b"stale-journal").unwrap();

    // Refuse overwrite by default
    assert!(matches!(
        manager
            .restore_key(&record.object_key, &target_db, &SqliteRestoreOptions::new())
            .await,
        Err(SqliteBackupError::TargetExists(_))
    ));
    assert_eq!(
        std::fs::read(&target_db).unwrap(),
        b"SQLite format 3\0old-db-content"
    );

    // Force overwrite & preserve previous
    let report = manager
        .restore_key(
            &record.object_key,
            &target_db,
            &SqliteRestoreOptions::new().with_overwrite_existing(true),
        )
        .await
        .unwrap();
    let prev = report.previous_backup_path.unwrap();
    assert!(prev.exists());
    assert_eq!(
        std::fs::read(&prev).unwrap(),
        b"SQLite format 3\0old-db-content"
    );
    assert!(!wal_path.exists());
    assert!(!shm_path.exists());
    assert!(!journal_path.exists());

    // Keep previous disabled leaves no .pre-restore.bak
    let _ = std::fs::remove_file(&prev);
    let report_no_bak = manager
        .restore_key(
            &record.object_key,
            &target_db,
            &SqliteRestoreOptions::new()
                .with_overwrite_existing(true)
                .with_application_stopped(true)
                .with_keep_previous_backup(false),
        )
        .await
        .unwrap();
    assert_eq!(report_no_bak.previous_backup_path, None);
    assert!(!prev.exists());

    let mut conn = SqliteConnectOptions::new()
        .filename(&target_db)
        .read_only(true)
        .connect()
        .await
        .unwrap();
    let body: String = sqlx::query_scalar("SELECT body FROM notes")
        .fetch_one(&mut conn)
        .await
        .unwrap();
    let _ = conn.close().await;
    assert_eq!(body, "from-backup");

    let _ = std::fs::remove_dir_all(root);
}

#[cfg(any(
    feature = "strict-sqlite",
    feature = "drivers-all",
    feature = "queue-sqlite"
))]
#[tokio::test]
async fn restore_rejects_corrupt_sqlite_checksum_mismatch_and_oversized_payloads() {
    let root = temp_dir("validation");
    let src_db = root.join("src.db");
    let target_db = root.join("target.db");
    let backup_dir = root.join("backups");

    let pool = init_sqlite_pool_at(&src_db).await;
    sqlx::query("CREATE TABLE k (v TEXT)")
        .execute(&pool)
        .await
        .unwrap();
    let manager = SqliteBackupManager::new(
        Storage::local(backup_dir.to_string_lossy()),
        SqliteBackupConfig::new().with_staging_dir(root.join("staging")),
    )
    .unwrap();
    let record = manager.backup_sqlite_file(&src_db).await.unwrap();
    pool.close().await;

    // 1. Checksum mismatch
    assert!(matches!(
        manager
            .restore_key(
                &record.object_key,
                &target_db,
                &SqliteRestoreOptions::new().with_expected_sha256("0".repeat(64))
            )
            .await,
        Err(SqliteBackupError::IntegrityCheckFailed(_))
    ));
    assert!(!target_db.exists());

    // 2. Non-SQLite magic
    let storage = Storage::local(backup_dir.to_string_lossy());
    storage
        .put("backups/sqlite/not-db.db", b"not-sqlite-payload")
        .await
        .unwrap();
    assert!(matches!(
        manager
            .restore_key(
                "backups/sqlite/not-db.db",
                &target_db,
                &SqliteRestoreOptions::new().with_require_checksum(false)
            )
            .await,
        Err(SqliteBackupError::IntegrityCheckFailed(_))
    ));

    // 3. Valid SQLite header but corrupted B-tree fails PRAGMA integrity_check
    let mut corrupt = vec![0u8; 4096];
    corrupt[..16].copy_from_slice(b"SQLite format 3\0");
    corrupt[16..].fill(0xAA);
    storage
        .put("backups/sqlite/corrupt.db", &corrupt)
        .await
        .unwrap();
    assert!(matches!(
        manager
            .restore_key(
                "backups/sqlite/corrupt.db",
                &target_db,
                &SqliteRestoreOptions::new().with_require_checksum(false)
            )
            .await,
        Err(SqliteBackupError::IntegrityCheckFailed(_))
    ));
    assert!(!target_db.exists());
    assert!(
        !std::fs::read_dir(&root)
            .unwrap()
            .filter_map(Result::ok)
            .any(|e| e
                .file_name()
                .to_string_lossy()
                .starts_with(".rullst-restore-"))
    );

    // 4. Missing checksum refused when require_checksum = true
    let valid_bytes = storage.get(&record.object_key).await.unwrap();
    storage
        .put("backups/sqlite/no-meta.db", &valid_bytes)
        .await
        .unwrap();
    assert!(matches!(
        manager
            .restore_key(
                "backups/sqlite/no-meta.db",
                &target_db,
                &SqliteRestoreOptions::new()
            )
            .await,
        Err(SqliteBackupError::IntegrityCheckFailed(_))
    ));

    // 5. Size limit enforced on restore
    let tiny_limit = SqliteBackupManager::new(
        Storage::local(backup_dir.to_string_lossy()),
        SqliteBackupConfig::new().with_max_backup_bytes(8),
    )
    .unwrap();
    assert!(matches!(
        tiny_limit
            .restore_key(&record.object_key, &target_db, &SqliteRestoreOptions::new())
            .await,
        Err(SqliteBackupError::SizeLimit { .. })
    ));

    let _ = std::fs::remove_dir_all(root);
}

#[cfg(any(
    feature = "strict-sqlite",
    feature = "drivers-all",
    feature = "queue-sqlite"
))]
#[tokio::test]
async fn retention_prunes_oldest_backups_beyond_limit() {
    let root = temp_dir("retention");
    let src_db = root.join("src.db");
    let backup_dir = root.join("backups");

    let pool = init_sqlite_pool_at(&src_db).await;
    sqlx::query("CREATE TABLE t (x INTEGER)")
        .execute(&pool)
        .await
        .unwrap();

    let storage = Storage::local(backup_dir.to_string_lossy());
    let manager = SqliteBackupManager::new(
        storage.clone(),
        SqliteBackupConfig::new()
            .with_retention_count(Some(2))
            .with_staging_dir(root.join("staging")),
    )
    .unwrap();

    let r1 = manager.backup_sqlite_file(&src_db).await.unwrap();
    let r2 = manager.backup_sqlite_file(&src_db).await.unwrap();
    // At limit (2), neither snapshot should be evicted yet.
    assert_eq!(manager.list_backups().await.unwrap().len(), 2);
    assert!(storage.get(&r1.object_key).await.is_ok());
    assert!(storage.get(&r2.object_key).await.is_ok());

    let r3 = manager.backup_sqlite_file(&src_db).await.unwrap();
    pool.close().await;

    let listed = manager.list_backups().await.unwrap();
    assert_eq!(listed, vec![r3.clone(), r2.clone()]);
    assert!(matches!(
        storage.get(&r1.object_key).await,
        Err(StorageError::NotFound(_))
    ));
    assert!(matches!(
        storage.get(&format!("{}.meta.json", r1.object_key)).await,
        Err(StorageError::NotFound(_))
    ));
    assert!(storage.get(&r2.object_key).await.is_ok());
    assert!(storage.get(&r3.object_key).await.is_ok());

    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn non_sqlite_driver_is_rejected_and_scheduler_validates_cron() {
    let root = temp_dir("driver-guard");
    let manager = SqliteBackupManager::new(
        Storage::local(root.to_string_lossy()),
        SqliteBackupConfig::new(),
    )
    .unwrap();

    assert!(
        manager
            .schedule_on(Scheduler::new(), "invalid cron")
            .is_err()
    );
    let scheduled = manager.schedule_on(Scheduler::new(), "0 3 * * *").unwrap();
    let handle = scheduled.start().unwrap();
    assert!(handle.shutdown().await.is_ok());
    assert!(matches!(
        manager
            .restore_latest(root.join("out.db"), &SqliteRestoreOptions::new())
            .await,
        Err(SqliteBackupError::NoBackupsFound)
    ));
    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn backup_pool_rejects_postgres_driver_and_size_limit() {
    let root = temp_dir("pg-guard");
    #[cfg(not(any(
        feature = "strict-postgres",
        feature = "strict-mysql",
        feature = "strict-sqlite"
    )))]
    sqlx::any::install_default_drivers();

    #[cfg(feature = "strict-postgres")]
    let lazy_url = "postgres://127.0.0.1:1/unused";
    #[cfg(all(feature = "strict-mysql", not(feature = "strict-postgres")))]
    let lazy_url = "mysql://127.0.0.1:1/unused";
    #[cfg(not(any(feature = "strict-postgres", feature = "strict-mysql")))]
    let lazy_url = "sqlite::memory:";

    let lazy_pool = rullst_orm::RullstPoolOptions::new()
        .acquire_timeout(std::time::Duration::from_millis(100))
        .connect_lazy(lazy_url)
        .unwrap();

    let manager = SqliteBackupManager::new(
        Storage::local(root.to_string_lossy()),
        SqliteBackupConfig::new().with_max_backup_bytes(8),
    )
    .unwrap();
    assert!(matches!(
        manager.backup_pool(&lazy_pool, "postgres").await,
        Err(SqliteBackupError::UnsupportedDriver(ref driver)) if driver == "postgres"
    ));
    lazy_pool.close().await;

    #[cfg(any(
        feature = "strict-sqlite",
        feature = "drivers-all",
        feature = "queue-sqlite"
    ))]
    {
        let src_db = root.join("src.db");
        let pool = init_sqlite_pool_at(&src_db).await;
        sqlx::query("CREATE TABLE tiny (x INTEGER)")
            .execute(&pool)
            .await
            .unwrap();
        pool.close().await;
        assert!(matches!(
            manager.backup_sqlite_file(&src_db).await,
            Err(SqliteBackupError::SizeLimit { .. })
        ));
    }

    let _ = std::fs::remove_dir_all(root);
}

#[cfg(all(
    any(
        feature = "strict-sqlite",
        feature = "drivers-all",
        feature = "queue-sqlite"
    ),
    not(any(feature = "strict-postgres", feature = "strict-mysql"))
))]
#[tokio::test]
async fn backup_pool_executes_vacuum_into_on_sqlite_rullst_pool() {
    let root = temp_dir("rullst-pool");
    let src_db = root.join("src.db");
    #[cfg(not(feature = "strict-sqlite"))]
    sqlx::any::install_default_drivers();
    // `sqlite:<path>` keeps a Windows drive letter; `sqlite://C:…` reads it as a host.
    let url = format!("sqlite:{}?mode=rwc", src_db.to_string_lossy());
    let pool = rullst_orm::RullstPoolOptions::new()
        .max_connections(1)
        .connect(&url)
        .await
        .unwrap();
    sqlx::query("CREATE TABLE p (v INTEGER)")
        .execute(&pool)
        .await
        .unwrap();
    let manager = SqliteBackupManager::new(
        Storage::local(root.to_string_lossy()),
        SqliteBackupConfig::new(),
    )
    .unwrap();
    let record = manager.backup_pool(&pool, "sqlite").await.unwrap();
    assert!(record.size_bytes >= 16);
    pool.close().await;
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn config_validation_and_url_parsing_enforce_bounds() {
    for bad_prefix in ["", "/abs", "trailing/", "a/../b", "a\\b", "bad\0prefix"] {
        assert!(matches!(
            SqliteBackupConfig::new().with_prefix(bad_prefix).validate(),
            Err(SqliteBackupError::InvalidConfiguration(_))
        ));
    }
    assert!(
        SqliteBackupConfig::new()
            .with_max_backup_bytes(0)
            .validate()
            .is_err()
    );
    assert!(
        SqliteBackupConfig::new()
            .with_retention_count(Some(0))
            .validate()
            .is_err()
    );

    assert_eq!(
        sqlite_path_from_url("sqlite://data/my%20app.db?mode=rwc").unwrap(),
        PathBuf::from("data/my app.db")
    );
    assert!(matches!(
        sqlite_path_from_url("postgres://localhost/app"),
        Err(SqliteBackupError::UnsupportedDriver(_))
    ));
    assert!(matches!(
        sqlite_path_from_url("sqlite::memory:"),
        Err(SqliteBackupError::UnsupportedDriver(_))
    ));
    assert!(matches!(
        sqlite_path_from_url("sqlite://foo.db?mode=memory"),
        Err(SqliteBackupError::UnsupportedDriver(_))
    ));
}

#[test]
fn settings_fail_closed_in_staging_and_production() {
    let map = |pairs: &[(&str, &str)]| {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect();
        move |name: &str| Ok(map.get(name).cloned())
    };

    // Development defaults to local storage/backups cleanly
    assert!(settings::manager_from_settings(Environment::Development, map(&[])).is_ok());

    // Staging/Production fail closed when driver or local dir is missing
    assert!(settings::manager_from_settings(Environment::Production, map(&[])).is_err());
    assert!(
        settings::manager_from_settings(
            Environment::Staging,
            map(&[("RULLST_BACKUP_DRIVER", "local")])
        )
        .is_err()
    );
    assert!(
        settings::manager_from_settings(
            Environment::Production,
            map(&[
                ("RULLST_BACKUP_DRIVER", "local"),
                ("RULLST_BACKUP_LOCAL_DIR", "/var/backups/rullst"),
            ])
        )
        .is_ok()
    );

    #[cfg(feature = "storage-s3")]
    {
        // Bunny mock allowed in dev, refused in production
        assert!(
            settings::manager_from_settings(
                Environment::Development,
                map(&[
                    ("RULLST_BACKUP_DRIVER", "bunny"),
                    ("RULLST_BACKUP_BUNNY_ZONE", "app-zone"),
                    ("RULLST_BACKUP_BUNNY_ACCESS_KEY", "mock_bunny"),
                ])
            )
            .is_ok()
        );
        assert!(
            settings::manager_from_settings(
                Environment::Production,
                map(&[
                    ("RULLST_BACKUP_DRIVER", "bunny"),
                    ("RULLST_BACKUP_BUNNY_ZONE", "app-zone"),
                    ("RULLST_BACKUP_BUNNY_ACCESS_KEY", "mock_bunny"),
                ])
            )
            .is_err()
        );
        let live_bunny = settings::manager_from_settings(
            Environment::Production,
            map(&[
                ("RULLST_BACKUP_DRIVER", "bunny"),
                ("RULLST_BACKUP_BUNNY_ZONE", "app-zone"),
                ("RULLST_BACKUP_BUNNY_REGION", "ny"),
                ("RULLST_BACKUP_BUNNY_ACCESS_KEY", "live-bunny-key-123"),
            ]),
        )
        .unwrap();
        assert!(!live_bunny.storage().is_cloud_mock());
    }
}
