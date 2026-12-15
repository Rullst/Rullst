//! What `db:backup` and `db:restore` print.

use super::backup::{backup_summary, restore_summary};
use crate::db::backup::{
    SqliteBackupConfig, SqliteBackupManager, SqliteBackupRecord, SqliteRestoreReport,
};
use crate::storage::Storage;
use std::path::PathBuf;

fn report(previous_backup_path: Option<&str>, previous_backup_is_raw: bool) -> SqliteRestoreReport {
    SqliteRestoreReport {
        object_key: "backups/sqlite/20261215T010203Z-abcdef12.db".to_string(),
        target_path: PathBuf::from("data/app.db"),
        sha256: "0".repeat(64),
        size_bytes: 4096,
        previous_backup_path: previous_backup_path.map(PathBuf::from),
        previous_backup_is_raw,
    }
}

#[test]
fn db_restore_says_where_the_replaced_database_was_kept() {
    let done = format!(
        "SQLite restore complete: key=backups/sqlite/20261215T010203Z-abcdef12.db -> {} size=4096 sha256={}",
        PathBuf::from("data/app.db").display(),
        "0".repeat(64)
    );
    assert_eq!(restore_summary(&report(None, false)), done);

    let kept = PathBuf::from("data/app.db.pre-restore-20261215T010203Z-abcdef12.bak");
    assert_eq!(
        restore_summary(&report(kept.to_str(), false)),
        format!(
            "{done}\nThe replaced database was kept at {}",
            kept.display()
        )
    );
    let raw = restore_summary(&report(kept.to_str(), true));
    assert!(raw.starts_with(&format!(
        "{done}\nThe replaced files were not a readable SQLite database"
    )));
    assert!(raw.contains(&format!(
        "kept unchanged at {} (with any -wal",
        kept.display()
    )));
}

fn record() -> SqliteBackupRecord {
    SqliteBackupRecord::new(
        "backups/sqlite/20261215T010203Z-abcdef12.db",
        "0".repeat(64),
        4096,
        "2026-12-15T01:02:03.000Z",
    )
}

#[test]
fn db_backup_reports_a_stored_backup() {
    let local =
        SqliteBackupManager::new(Storage::local("unused"), SqliteBackupConfig::new()).unwrap();
    assert_eq!(
        backup_summary(&local, &record()),
        format!(
            "SQLite backup complete: key=backups/sqlite/20261215T010203Z-abcdef12.db size=4096 sha256={}",
            "0".repeat(64)
        )
    );
}

#[cfg(feature = "storage-s3")]
#[test]
fn db_backup_says_when_the_offline_mock_stored_nothing() {
    use crate::storage::cloud::{CloudCredentials, CloudStorageConfig};

    // Empty credentials select the in-process offline mock (development only).
    for credentials in [
        CloudCredentials::new("", "").unwrap(),
        CloudCredentials::new("mock_access", "mock_secret").unwrap(),
    ] {
        let mock = SqliteBackupManager::new(
            Storage::s3("app-backups", "us-east-1")
                .with_cloud_config(CloudStorageConfig::new(credentials))
                .unwrap(),
            SqliteBackupConfig::new().with_max_backup_bytes(1024 * 1024),
        )
        .unwrap();
        let summary = backup_summary(&mock, &record());
        assert!(
            summary.starts_with("SQLite backup NOT stored:"),
            "{summary}"
        );
        assert!(
            summary.contains("offline mock and nothing was stored"),
            "{summary}"
        );
        assert!(
            summary.contains("key=backups/sqlite/20261215T010203Z-abcdef12.db size=4096"),
            "{summary}"
        );
        assert!(!summary.contains("complete"), "{summary}");
    }
}
