//! What `db:backup` and `db:restore` print.

use super::backup::restore_summary;
use crate::db::backup::SqliteRestoreReport;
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
        format!("{done}\nThe replaced database was kept at {}", kept.display())
    );
    let raw = restore_summary(&report(kept.to_str(), true));
    assert!(raw.starts_with(&format!("{done}\nThe replaced files were not a readable SQLite database")));
    assert!(raw.contains(&format!("kept unchanged at {} (with any -wal", kept.display())));
}
