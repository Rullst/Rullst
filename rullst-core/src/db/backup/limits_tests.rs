//! Cloud object limits of a backup destination (RSR-CD-01).

use super::*;
use crate::config::{ConfigError, Environment};
use crate::storage::cloud::{CloudCredentials, CloudStorageConfig};
use std::collections::HashMap;

const MIB: usize = 1024 * 1024;

fn settings(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Result<Option<String>, ConfigError> {
    let map: HashMap<String, String> = pairs
        .iter()
        .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
        .collect();
    move |name: &str| Ok(map.get(name).cloned())
}

fn mock_s3(config: CloudStorageConfig) -> Storage {
    Storage::s3("app-backups", "us-east-1")
        .with_cloud_config(config)
        .unwrap()
}

fn mock_credentials() -> CloudCredentials {
    CloudCredentials::new("mock_access", "mock_secret").unwrap()
}

#[test]
fn settings_path_keeps_small_cloud_limits_and_accepts_any_backup_limit() {
    use std::time::Duration;

    for driver in [
        &[
            ("RULLST_BACKUP_DRIVER", "s3"),
            ("RULLST_BACKUP_BUCKET", "app-backups"),
        ][..],
        &[
            ("RULLST_BACKUP_DRIVER", "r2"),
            ("RULLST_BACKUP_BUCKET", "app-backups"),
            (
                "RULLST_BACKUP_ACCOUNT_ID",
                "1234567890abcdef1234567890abcdef",
            ),
        ][..],
        &[
            ("RULLST_BACKUP_DRIVER", "bunny"),
            ("RULLST_BACKUP_BUNNY_ZONE", "app-backups"),
            ("RULLST_BACKUP_BUNNY_REGION", "ny"),
        ][..],
    ] {
        // Above the 256 MiB that 13.1.0-rc.1 allowed, up to 1 TiB.
        for (max_mib, expected) in [
            (None, 64 * MIB),
            (Some("256"), 256 * MIB),
            (Some("257"), 257 * MIB),
            (Some("1048576"), 1024 * 1024 * MIB),
        ] {
            let mut pairs = driver.to_vec();
            if let Some(max_mib) = max_mib {
                pairs.push(("RULLST_BACKUP_MAX_MIB", max_mib));
            }
            let manager =
                settings::manager_from_settings(Environment::Development, settings(&pairs))
                    .unwrap();
            assert_eq!(manager.config().max_backup_bytes(), expected, "{pairs:?}");
            // Snapshots are streamed: the buffered object limit and the
            // per-request deadline stay small whatever the backup limit.
            assert_eq!(
                manager.storage().cloud_limits(),
                Some((16 * MIB, Duration::from_secs(120))),
                "{pairs:?}"
            );
        }
        let mut zero = driver.to_vec();
        zero.push(("RULLST_BACKUP_MAX_MIB", "0"));
        assert!(matches!(
            settings::manager_from_settings(Environment::Development, settings(&zero)),
            Err(SqliteBackupError::InvalidConfiguration(_))
        ));
    }
}

#[test]
fn manager_accepts_a_cloud_destination_smaller_than_the_backup_limit() {
    // `CloudStorageConfig::new` keeps 16 MiB per buffered object; snapshots
    // are streamed and limited by `max_backup_bytes` alone.
    let default_cloud = mock_s3(CloudStorageConfig::new(mock_credentials()));
    for max in [16 * MIB, 64 * MIB, 300 * MIB] {
        assert!(
            SqliteBackupManager::new(
                default_cloud.clone(),
                SqliteBackupConfig::new().with_max_backup_bytes(max)
            )
            .is_ok()
        );
    }
    assert!(SqliteBackupManager::new(Storage::local("unused"), SqliteBackupConfig::new()).is_ok());
}

#[cfg(any(
    feature = "strict-sqlite",
    feature = "drivers-all",
    feature = "queue-sqlite"
))]
#[tokio::test]
async fn settings_path_backs_up_and_restores_a_database_above_16_mib() {
    use sqlx::Connection as _;

    let root = super::tests::temp_dir("cloud-17mib");
    let db_path = root.join("large.db");
    let pool = super::tests::init_sqlite_pool_at(&db_path).await;
    sqlx::query("CREATE TABLE blobs (id INTEGER PRIMARY KEY, body BLOB NOT NULL)")
        .execute(&pool)
        .await
        .unwrap();
    for _ in 0..17 {
        sqlx::query("INSERT INTO blobs (body) VALUES (randomblob(1048576))")
            .execute(&pool)
            .await
            .unwrap();
    }
    pool.close().await;
    assert!(std::fs::metadata(&db_path).unwrap().len() > 17 * 1024 * 1024);

    // No credentials in development: the deterministic offline mock, whose
    // buffered object limit (16 MiB) is below the snapshot.
    let manager = settings::manager_from_settings(
        Environment::Development,
        settings(&[
            ("RULLST_BACKUP_DRIVER", "s3"),
            ("RULLST_BACKUP_BUCKET", "app-backups"),
            ("RULLST_BACKUP_MAX_MIB", "32"),
        ]),
    )
    .unwrap();
    assert!(manager.storage().is_cloud_mock());
    assert_eq!(manager.storage().cloud_limits().unwrap().0, 16 * MIB);

    let record = manager.backup_sqlite_file(&db_path).await.unwrap();
    assert!(record.size_bytes > 17 * 1024 * 1024);

    let restored = root.join("restored.db");
    let report = manager
        .restore_latest(&restored, &SqliteRestoreOptions::new())
        .await
        .unwrap();
    assert_eq!(report.sha256, record.sha256);

    let options = sqlx::sqlite::SqliteConnectOptions::new()
        .filename(&restored)
        .read_only(true);
    let mut conn = sqlx::sqlite::SqliteConnection::connect_with(&options)
        .await
        .unwrap();
    let rows: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM blobs")
        .fetch_one(&mut conn)
        .await
        .unwrap();
    let _ = conn.close().await;
    assert_eq!(rows, 17);

    let _ = std::fs::remove_dir_all(root);
}
