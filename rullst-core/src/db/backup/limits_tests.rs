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
fn settings_path_sizes_the_cloud_destination_from_the_backup_limit() {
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
        for (max_mib, expected) in [
            (None, (64 * MIB, Duration::from_secs(120))),
            (Some("120"), (120 * MIB, Duration::from_secs(120))),
            (Some("121"), (121 * MIB, Duration::from_secs(121))),
            (Some("256"), (256 * MIB, Duration::from_secs(256))),
        ] {
            let mut pairs = driver.to_vec();
            if let Some(max_mib) = max_mib {
                pairs.push(("RULLST_BACKUP_MAX_MIB", max_mib));
            }
            let manager =
                settings::manager_from_settings(Environment::Development, settings(&pairs))
                    .unwrap();
            assert_eq!(
                manager.storage().cloud_limits(),
                Some(expected),
                "{pairs:?}"
            );
        }
        let mut too_large = driver.to_vec();
        too_large.push(("RULLST_BACKUP_MAX_MIB", "257"));
        assert!(matches!(
            settings::manager_from_settings(Environment::Development, settings(&too_large)),
            Err(SqliteBackupError::InvalidConfiguration(_))
        ));
    }

    // One second per started MiB, never below 120 seconds.
    assert_eq!(settings::cloud_deadline(1), Duration::from_secs(120));
    assert_eq!(
        settings::cloud_deadline(120 * MIB),
        Duration::from_secs(120)
    );
    assert_eq!(
        settings::cloud_deadline(120 * MIB + 1),
        Duration::from_secs(121)
    );
    assert_eq!(
        settings::cloud_deadline(200 * MIB),
        Duration::from_secs(200)
    );
}

#[test]
fn manager_refuses_a_cloud_destination_smaller_than_the_backup_limit() {
    // `CloudStorageConfig::new` keeps 16 MiB per object.
    let default_cloud = mock_s3(CloudStorageConfig::new(mock_credentials()));
    assert!(matches!(
        SqliteBackupManager::new(default_cloud.clone(), SqliteBackupConfig::new()),
        Err(SqliteBackupError::InvalidConfiguration(ref message))
            if message.contains("16777216") && message.contains("67108864")
    ));
    assert!(matches!(
        SqliteBackupManager::new(
            default_cloud.clone(),
            SqliteBackupConfig::new().with_max_backup_bytes(16 * MIB + 1)
        ),
        Err(SqliteBackupError::InvalidConfiguration(_))
    ));
    assert!(
        SqliteBackupManager::new(
            default_cloud,
            SqliteBackupConfig::new().with_max_backup_bytes(16 * MIB)
        )
        .is_ok()
    );

    let raised = mock_s3(
        CloudStorageConfig::new(mock_credentials())
            .with_limits(64 * MIB, std::time::Duration::from_secs(120))
            .unwrap(),
    );
    assert!(SqliteBackupManager::new(raised, SqliteBackupConfig::new()).is_ok());
    // Local storage has no object limit of its own.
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

    // No credentials in development: the deterministic offline mock.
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
