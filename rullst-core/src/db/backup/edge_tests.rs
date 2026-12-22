use super::*;
use crate::config::Environment;
use std::collections::HashMap;
use std::path::Path;

#[test]
fn config_constants_builders_getters_and_exact_bounds() {
    assert_eq!(DEFAULT_MAX_BACKUP_BYTES, 67_108_864);
    assert_eq!(index::MAX_INDEX_BYTES, 262_144);
    assert_eq!(MAX_RETENTION_COUNT, 256);

    let staging = Path::new("/tmp/custom-staging");
    let cfg = SqliteBackupConfig::new()
        .with_prefix("tenant/backups")
        .with_max_backup_bytes(1)
        .with_retention_count(Some(1))
        .with_staging_dir(staging);
    assert_eq!(cfg.prefix(), "tenant/backups");
    assert_eq!(cfg.max_backup_bytes(), 1);
    assert_eq!(cfg.retention_count(), Some(1));
    assert_eq!(cfg.staging_dir(), Some(staging));
    assert!(cfg.validate().is_ok());

    let max_valid = SqliteBackupConfig::new()
        .with_prefix("a".repeat(256))
        .with_max_backup_bytes(usize::MAX)
        .with_retention_count(Some(MAX_RETENTION_COUNT));
    assert!(max_valid.validate().is_ok());
    // No ceiling of its own since snapshots are streamed (256 MiB in 13.1.0-rc.1).
    assert!(
        SqliteBackupConfig::new()
            .with_max_backup_bytes(256 * 1024 * 1024 + 1)
            .validate()
            .is_ok()
    );

    let no_retention = SqliteBackupConfig::new().with_retention_count(None);
    assert!(no_retention.validate().is_ok());

    assert!(
        SqliteBackupConfig::new()
            .with_prefix("a".repeat(257))
            .validate()
            .is_err()
    );
    assert!(
        SqliteBackupConfig::new()
            .with_max_backup_bytes(0)
            .validate()
            .is_err()
    );
    assert!(
        SqliteBackupConfig::new()
            .with_retention_count(Some(MAX_RETENTION_COUNT + 1))
            .validate()
            .is_err()
    );

    for bad_key in [
        "",
        "a\\b",
        "a\nb",
        "/leading",
        "trailing/",
        "a//b",
        ".",
        "..",
    ] {
        assert!(snapshot::validate_prefix(bad_key).is_err());
        assert!(snapshot::validate_object_key(bad_key).is_err());
    }
    assert!(snapshot::validate_object_key(&"k".repeat(1024)).is_ok());
    assert!(snapshot::validate_object_key(&"k".repeat(1025)).is_err());

    assert_eq!(
        snapshot::sha256_hex(b"hello"),
        "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
    );
    assert_eq!(
        snapshot::compact_utc_stamp("2026-12-08T01:02:03.456Z"),
        "20261208T010203Z"
    );
    assert_eq!(
        restore::restore_parent_dir(Path::new("app.db")),
        Path::new(".")
    );
    assert_eq!(
        restore::restore_parent_dir(Path::new("/var/data/app.db")),
        Path::new("/var/data")
    );
}

#[tokio::test]
async fn manager_from_project_dir_and_accessors_and_orm_uninitialized() {
    let root = super::tests::temp_dir("from-project");
    let backup_dir = root.join("store");
    std::fs::write(
        root.join(".env"),
        format!(
            "RULLST_BACKUP_DRIVER=local\nRULLST_BACKUP_LOCAL_DIR={}\nRULLST_BACKUP_PREFIX=proj/db\n",
            backup_dir.to_string_lossy().replace('\\', "/")
        ),
    )
    .unwrap();

    let manager = SqliteBackupManager::from_project_dir(&root).unwrap();
    assert_eq!(manager.config().prefix(), "proj/db");
    manager.storage().put("ping.txt", b"pong").await.unwrap();
    assert_eq!(manager.storage().get("ping.txt").await.unwrap(), b"pong");
    assert!(matches!(
        manager.backup_orm().await,
        Err(SqliteBackupError::Database(_))
    ));
    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn snapshot_list_index_and_finalize_exact_boundaries() {
    let root = super::tests::temp_dir("snap-bounds");
    let backup_dir = root.join("backups");
    let storage = Storage::local(backup_dir.to_string_lossy());
    let manager =
        SqliteBackupManager::new(storage.clone(), SqliteBackupConfig::new().with_prefix("b"))
            .unwrap();

    // MAX_INDEX_BYTES = 256 * 1024 exact accept / reject
    let mut exact_index = vec![b' '; index::MAX_INDEX_BYTES];
    exact_index[0] = b'[';
    exact_index[1] = b']';
    storage.put("b/index.json", &exact_index).await.unwrap();
    assert!(manager.list_backups().await.unwrap().is_empty());

    exact_index.push(b' ');
    storage.put("b/index.json", &exact_index).await.unwrap();
    assert!(matches!(
        manager.list_backups().await,
        Err(SqliteBackupError::IntegrityCheckFailed(_))
    ));

    // Invalid JSON in index.json fails IntegrityCheckFailed
    storage.put("b/index.json", b"{not-json").await.unwrap();
    assert!(matches!(
        manager.list_backups().await,
        Err(SqliteBackupError::IntegrityCheckFailed(_))
    ));

    // finalize_snapshot rejects non-SQLite magic bytes
    let non_sqlite = root.join("bad.bin");
    std::fs::write(&non_sqlite, vec![b'X'; 32]).unwrap();
    assert!(matches!(
        snapshot::finalize_snapshot(&manager, &non_sqlite, "12345678", None).await,
        Err(SqliteBackupError::IntegrityCheckFailed(_))
    ));

    // finalize_snapshot exact max_backup_bytes boundary
    let fake_sqlite = root.join("ok-size.db");
    let mut payload = vec![0u8; 64];
    payload[..16].copy_from_slice(snapshot::SQLITE_MAGIC);
    std::fs::write(&fake_sqlite, &payload).unwrap();

    let exact_mgr = SqliteBackupManager::new(
        Storage::local(root.join("b-exact").to_string_lossy()),
        SqliteBackupConfig::new().with_max_backup_bytes(64),
    )
    .unwrap();
    let rec = snapshot::finalize_snapshot(&exact_mgr, &fake_sqlite, "abcdef12", None)
        .await
        .unwrap();
    assert_eq!(rec.size_bytes, 64);

    let smaller_mgr = SqliteBackupManager::new(
        Storage::local(root.join("b-small").to_string_lossy()),
        SqliteBackupConfig::new().with_max_backup_bytes(63),
    )
    .unwrap();
    assert!(matches!(
        snapshot::finalize_snapshot(&smaller_mgr, &fake_sqlite, "abcdef12", None).await,
        Err(SqliteBackupError::SizeLimit {
            actual_bytes: 64,
            max_bytes: 63
        })
    ));

    let _ = std::fs::remove_dir_all(root);
}

#[cfg(any(
    feature = "strict-sqlite",
    feature = "drivers-all",
    feature = "queue-sqlite"
))]
#[tokio::test]
async fn restore_checksum_variants_exact_size_boundary_and_sidecar_errors() {
    let root = super::tests::temp_dir("restore-edge");
    let src_db = root.join("src.db");
    let target_db = root.join("target.db");
    let backup_dir = root.join("backups");

    let pool = super::tests::init_sqlite_pool_at(&src_db).await;
    sqlx::query("CREATE TABLE e (v TEXT)")
        .execute(&pool)
        .await
        .unwrap();
    pool.close().await;

    let storage = Storage::local(backup_dir.to_string_lossy());
    let manager = SqliteBackupManager::new(
        storage.clone(),
        SqliteBackupConfig::new().with_staging_dir(root.join("staging")),
    )
    .unwrap();
    let rec = manager.backup_sqlite_file(&src_db).await.unwrap();
    let size = usize::try_from(rec.size_bytes).unwrap();

    // Target path validation & object_key length bound
    assert!(matches!(
        manager
            .restore_key(&rec.object_key, "", &SqliteRestoreOptions::new())
            .await,
        Err(SqliteBackupError::InvalidConfiguration(_))
    ));
    assert!(matches!(
        manager
            .restore_key(&rec.object_key, ":memory:", &SqliteRestoreOptions::new())
            .await,
        Err(SqliteBackupError::InvalidConfiguration(_))
    ));
    let exact_max_key = format!(
        "{}/{}/{}/{}/{}",
        "a".repeat(200),
        "b".repeat(200),
        "c".repeat(200),
        "d".repeat(200),
        "e".repeat(220)
    );
    assert_eq!(exact_max_key.len(), 1024);
    assert!(matches!(
        manager
            .restore_key(&exact_max_key, &target_db, &SqliteRestoreOptions::new())
            .await,
        // Validate accepts a 1024-byte key; on macOS (PATH_MAX = 1024),
        // joining the tempdir prefix hits ENAMETOOLONG (StorageError::Io).
        Err(SqliteBackupError::Storage(
            StorageError::NotFound(_) | StorageError::Io(_)
        ))
    ));
    assert!(matches!(
        manager
            .restore_key(&"a".repeat(1025), &target_db, &SqliteRestoreOptions::new())
            .await,
        Err(SqliteBackupError::InvalidConfiguration(_))
    ));

    // Exact max_backup_bytes on restore succeeds at N and fails at N - 1
    let exact_mgr = SqliteBackupManager::new(
        storage.clone(),
        SqliteBackupConfig::new().with_max_backup_bytes(size),
    )
    .unwrap();
    let upper_opts = SqliteRestoreOptions::new()
        .with_expected_sha256(rec.sha256.to_ascii_uppercase())
        .with_overwrite_existing(true)
        .with_application_stopped(true);
    let report = exact_mgr
        .restore_key(&rec.object_key, &target_db, &upper_opts)
        .await
        .unwrap();
    assert_eq!(report.sha256, rec.sha256);

    let under_mgr = SqliteBackupManager::new(
        storage.clone(),
        SqliteBackupConfig::new().with_max_backup_bytes(size - 1),
    )
    .unwrap();
    assert!(matches!(
        under_mgr
            .restore_key(
                &rec.object_key,
                &target_db,
                &SqliteRestoreOptions::new()
                    .with_overwrite_existing(true)
                    .with_application_stopped(true)
            )
            .await,
        Err(SqliteBackupError::SizeLimit { .. })
    ));

    // Invalid expected_sha256 formats
    for bad_hex in ["a".repeat(63), "z".repeat(64)] {
        assert!(matches!(
            manager
                .restore_key(
                    &rec.object_key,
                    &target_db,
                    &SqliteRestoreOptions::new()
                        .with_overwrite_existing(true)
                        .with_application_stopped(true)
                        .with_expected_sha256(bad_hex)
                )
                .await,
            Err(SqliteBackupError::InvalidConfiguration(_))
        ));
    }

    // Sidecar validation: wrong key, wrong size, wrong sha, invalid JSON
    let meta_key = format!("{}.meta.json", rec.object_key);
    let orig_meta = storage.get(&meta_key).await.unwrap();

    for mutated in [
        serde_json::to_vec(&SqliteBackupRecord::new(
            "backups/sqlite/other.db",
            &rec.sha256,
            rec.size_bytes,
            &rec.created_at_utc,
        ))
        .unwrap(),
        serde_json::to_vec(&SqliteBackupRecord::new(
            &rec.object_key,
            &rec.sha256,
            rec.size_bytes + 1,
            &rec.created_at_utc,
        ))
        .unwrap(),
        serde_json::to_vec(&SqliteBackupRecord::new(
            &rec.object_key,
            "0".repeat(64),
            rec.size_bytes,
            &rec.created_at_utc,
        ))
        .unwrap(),
        b"{bad".to_vec(),
    ] {
        storage.put(&meta_key, &mutated).await.unwrap();
        assert!(matches!(
            manager
                .restore_key(
                    &rec.object_key,
                    &target_db,
                    &SqliteRestoreOptions::new()
                        .with_overwrite_existing(true)
                        .with_application_stopped(true)
                )
                .await,
            Err(SqliteBackupError::IntegrityCheckFailed(_))
        ));
    }
    storage.put(&meta_key, &orig_meta).await.unwrap();

    // Missing sidecar allowed when require_checksum = false
    storage.delete(&meta_key).await.unwrap();
    assert!(
        manager
            .restore_key(
                &rec.object_key,
                &target_db,
                &SqliteRestoreOptions::new()
                    .with_overwrite_existing(true)
                    .with_application_stopped(true)
                    .with_require_checksum(false)
            )
            .await
            .is_ok()
    );
    storage.put(&meta_key, &orig_meta).await.unwrap();

    // A sidecar that is a directory: either the safety copy cannot copy it
    // (Io), or it is set aside, so it never sits beside the restored file.
    let wal_dir = root.join("target.db-wal");
    std::fs::create_dir_all(&wal_dir).unwrap();
    std::fs::write(wal_dir.join("keep"), b"x").unwrap();
    let result = manager
        .restore_key(
            &rec.object_key,
            &target_db,
            &SqliteRestoreOptions::new()
                .with_overwrite_existing(true)
                .with_application_stopped(true),
        )
        .await;
    match result {
        Err(SqliteBackupError::Io(_)) => assert!(wal_dir.join("keep").exists()),
        Ok(_) => assert!(!wal_dir.exists()),
        other => panic!("{other:?}"),
    }

    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn url_percent_decoding_and_settings_variants() {
    // The URL cases are in `url_tests`.
    let map = |pairs: &[(&str, &str)]| {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect();
        move |name: &str| Ok(map.get(name).cloned())
    };

    let dev = settings::manager_from_settings(
        Environment::Development,
        map(&[
            ("RULLST_BACKUP_DRIVER", "  "),
            ("RULLST_BACKUP_PREFIX", "env/sqlite"),
            ("RULLST_BACKUP_MAX_MIB", "2"),
            ("RULLST_BACKUP_RETENTION", "5"),
        ]),
    )
    .unwrap();
    assert_eq!(dev.config().prefix(), "env/sqlite");
    assert_eq!(dev.config().max_backup_bytes(), 2 * 1024 * 1024);
    assert_eq!(dev.config().retention_count(), Some(5));

    for bad_pair in [
        ("RULLST_BACKUP_MAX_MIB", "abc"),
        ("RULLST_BACKUP_RETENTION", "abc"),
        ("RULLST_BACKUP_DRIVER", "ftp"),
    ] {
        assert!(
            settings::manager_from_settings(Environment::Development, map(&[bad_pair])).is_err()
        );
    }

    assert!(matches!(
        settings::manager_from_settings(
            Environment::Production,
            map(&[("RULLST_BACKUP_LOCAL_DIR", "/var/backups/rullst")])
        ),
        Err(SqliteBackupError::InvalidConfiguration(ref msg)) if msg.contains("RULLST_BACKUP_DRIVER")
    ));

    #[cfg(feature = "storage-s3")]
    {
        assert!(matches!(
            settings::manager_from_settings(
                Environment::Production,
                map(&[
                    ("RULLST_BACKUP_DRIVER", "bunny"),
                    ("RULLST_BACKUP_BUNNY_ZONE", "app-zone"),
                ])
            ),
            Err(SqliteBackupError::InvalidConfiguration(ref msg)) if msg.contains("RULLST_BACKUP_BUNNY_ACCESS_KEY")
        ));
        for driver in ["s3", "r2", "bunny"] {
            assert!(
                settings::manager_from_settings(
                    Environment::Production,
                    map(&[("RULLST_BACKUP_DRIVER", driver)])
                )
                .is_err()
            );
        }
        let s3 = settings::manager_from_settings(
            Environment::Production,
            map(&[
                ("RULLST_BACKUP_DRIVER", "s3"),
                ("RULLST_BACKUP_BUCKET", "my-backups"),
                ("RULLST_BACKUP_REGION", "us-east-1"),
                ("RULLST_BACKUP_ACCESS_KEY_ID", "AKIAVALIDKEY123"),
                ("RULLST_BACKUP_SECRET_ACCESS_KEY", "secret-key-123"),
            ]),
        )
        .unwrap();
        assert!(!s3.storage().is_cloud_mock());

        let r2 = settings::manager_from_settings(
            Environment::Production,
            map(&[
                ("RULLST_BACKUP_DRIVER", "r2"),
                ("RULLST_BACKUP_BUCKET", "my-r2-backups"),
                (
                    "RULLST_BACKUP_ACCOUNT_ID",
                    "1234567890abcdef1234567890abcdef",
                ),
                ("RULLST_BACKUP_ACCESS_KEY_ID", "R2KEYVALID123"),
                ("RULLST_BACKUP_SECRET_ACCESS_KEY", "r2-secret-123"),
            ]),
        )
        .unwrap();
        assert!(!r2.storage().is_cloud_mock());

        assert!(
            settings::manager_from_settings(
                Environment::Development,
                map(&[
                    ("RULLST_BACKUP_DRIVER", "s3"),
                    ("RULLST_BACKUP_BUCKET", "dev-backups"),
                ])
            )
            .unwrap()
            .storage()
            .is_cloud_mock()
        );
        assert!(
            settings::manager_from_settings(
                Environment::Development,
                map(&[
                    ("RULLST_BACKUP_DRIVER", "r2"),
                    ("RULLST_BACKUP_BUCKET", "dev-r2"),
                    (
                        "RULLST_BACKUP_ACCOUNT_ID",
                        "1234567890abcdef1234567890abcdef"
                    ),
                ])
            )
            .unwrap()
            .storage()
            .is_cloud_mock()
        );
    }
}
