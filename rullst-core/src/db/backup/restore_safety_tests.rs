//! What a restore keeps of the database it replaces.

use super::*;
use sqlx::Connection as _;
use sqlx::sqlite::{SqliteConnectOptions, SqliteConnection};
use std::path::{Path, PathBuf};

async fn open(path: &Path) -> SqliteConnection {
    SqliteConnection::connect_with(
        &SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true),
    )
    .await
    .unwrap()
}

async fn count(path: &Path, table: &str) -> i64 {
    let mut conn = open(path).await;
    let count = sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT COUNT(*) FROM {table}")))
        .fetch_one(&mut conn)
        .await
        .unwrap();
    conn.close().await.unwrap();
    count
}

fn sidecar(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

/// A manager holding one snapshot of a database with one `restored` row.
async fn manager_with_snapshot(root: &Path) -> (SqliteBackupManager, String) {
    let source = root.join("source.db");
    let mut conn = open(&source).await;
    sqlx::query("CREATE TABLE marker (value TEXT NOT NULL)")
        .execute(&mut conn)
        .await
        .unwrap();
    sqlx::query("INSERT INTO marker (value) VALUES ('restored')")
        .execute(&mut conn)
        .await
        .unwrap();
    conn.close().await.unwrap();
    let manager = SqliteBackupManager::new(
        Storage::local(root.join("backups").to_string_lossy()),
        SqliteBackupConfig::new().with_staging_dir(root.join("staging")),
    )
    .unwrap();
    let record = manager.backup_sqlite_file(&source).await.unwrap();
    (manager, record.object_key)
}

fn force() -> SqliteRestoreOptions {
    SqliteRestoreOptions::new()
        .with_overwrite_existing(true)
        .with_application_stopped(true)
}

#[tokio::test]
async fn missing_target_keeps_nothing() {
    let root = super::tests::temp_dir("safety-missing");
    let (manager, key) = manager_with_snapshot(&root).await;
    let target = root.join("fresh.db");
    let report = manager.restore_key(&key, &target, &force()).await.unwrap();
    assert_eq!(report.previous_backup_path, None);
    assert!(!report.previous_backup_is_raw);
    assert_eq!(count(&target, "marker").await, 1);
    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn safety_copy_keeps_transactions_committed_only_to_the_wal() {
    let root = super::tests::temp_dir("safety-wal");
    let (manager, key) = manager_with_snapshot(&root).await;

    // A WAL database whose committed rows are only in `-wal`, as a process
    // killed before its last checkpoint leaves it.
    let live = root.join("live.db");
    let mut conn = open(&live).await;
    for statement in [
        "PRAGMA journal_mode = WAL",
        "PRAGMA wal_autocheckpoint = 0",
        "CREATE TABLE orders (id INTEGER PRIMARY KEY)",
        "INSERT INTO orders (id) VALUES (1), (2), (3)",
    ] {
        sqlx::query(sqlx::AssertSqlSafe(statement))
            .execute(&mut conn)
            .await
            .unwrap();
    }
    let target = root.join("crashed.db");
    std::fs::copy(&live, &target).unwrap();
    std::fs::copy(sidecar(&live, "-wal"), sidecar(&target, "-wal")).unwrap();
    conn.close().await.unwrap();

    let report = manager.restore_key(&key, &target, &force()).await.unwrap();
    assert!(!report.previous_backup_is_raw);
    let kept = report.previous_backup_path.unwrap();
    let name = kept.file_name().unwrap().to_string_lossy().into_owned();
    assert!(
        name.starts_with("crashed.db.pre-restore-") && name.ends_with(".bak"),
        "{name}"
    );
    // One self-contained file: no `-wal` beside the copy.
    assert!(!sidecar(&kept, "-wal").exists());
    assert_eq!(count(&kept, "orders").await, 3);
    assert_eq!(count(&target, "marker").await, 1);
    assert!(!sidecar(&target, "-wal").exists());

    // A second restore never overwrites the first safety copy.
    let first = std::fs::read(&kept).unwrap();
    let second = manager.restore_key(&key, &target, &force()).await.unwrap();
    let second_kept = second.previous_backup_path.unwrap();
    assert_ne!(second_kept, kept);
    assert_eq!(std::fs::read(&kept).unwrap(), first);
    assert_eq!(count(&second_kept, "marker").await, 1);

    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn restore_refuses_a_database_another_connection_holds_open() {
    let root = super::tests::temp_dir("safety-in-use");
    let (manager, key) = manager_with_snapshot(&root).await;

    let target = root.join("running.db");
    let mut app = open(&target).await;
    for statement in [
        "PRAGMA journal_mode = WAL",
        "CREATE TABLE sessions (id INTEGER PRIMARY KEY)",
        "INSERT INTO sessions (id) VALUES (7)",
    ] {
        sqlx::query(sqlx::AssertSqlSafe(statement))
            .execute(&mut app)
            .await
            .unwrap();
    }
    let before = std::fs::read(&target).unwrap();

    for options in [force(), force().with_keep_previous_backup(false)] {
        let result = manager.restore_key(&key, &target, &options).await;
        assert!(
            matches!(result, Err(SqliteBackupError::DatabaseInUse(ref path)) if path == &target.to_string_lossy()),
            "restored over an open database: {result:?}"
        );
    }
    assert_eq!(std::fs::read(&target).unwrap(), before);
    // Nothing was copied or left behind.
    let names: Vec<String> = std::fs::read_dir(&root)
        .unwrap()
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        !names
            .iter()
            .any(|name| name.contains("pre-restore") || name.starts_with(".rullst-restore-")),
        "{names:?}"
    );
    let rows: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sessions")
        .fetch_one(&mut app)
        .await
        .unwrap();
    assert_eq!(rows, 1);
    app.close().await.unwrap();

    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn unreadable_target_is_kept_raw_with_its_sidecars() {
    let root = super::tests::temp_dir("safety-raw");
    let (manager, key) = manager_with_snapshot(&root).await;

    let target = root.join("damaged.db");
    std::fs::write(&target, b"this file is not a database").unwrap();
    std::fs::write(sidecar(&target, "-journal"), b"journal bytes").unwrap();
    std::fs::write(sidecar(&target, "-wal"), b"wal bytes").unwrap();

    let report = manager.restore_key(&key, &target, &force()).await.unwrap();
    assert!(report.previous_backup_is_raw);
    let kept = report.previous_backup_path.unwrap();
    assert_eq!(
        std::fs::read(&kept).unwrap(),
        b"this file is not a database"
    );
    assert_eq!(
        std::fs::read(sidecar(&kept, "-journal")).unwrap(),
        b"journal bytes"
    );
    assert_eq!(std::fs::read(sidecar(&kept, "-wal")).unwrap(), b"wal bytes");
    assert!(!sidecar(&kept, "-shm").exists());
    assert!(!sidecar(&target, "-journal").exists());
    assert_eq!(count(&target, "marker").await, 1);

    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn damaged_database_with_a_readable_header_is_kept_raw() {
    let root = super::tests::temp_dir("safety-damaged");
    let (manager, key) = manager_with_snapshot(&root).await;

    // A valid first page (header and schema), garbage after it: the lock is
    // taken, `VACUUM INTO` fails reading the table.
    let target = root.join("damaged.db");
    let mut conn = open(&target).await;
    sqlx::query("CREATE TABLE payloads (body BLOB NOT NULL)")
        .execute(&mut conn)
        .await
        .unwrap();
    for _ in 0..20 {
        sqlx::query("INSERT INTO payloads (body) VALUES (randomblob(3000))")
            .execute(&mut conn)
            .await
            .unwrap();
    }
    conn.close().await.unwrap();
    let mut bytes = std::fs::read(&target).unwrap();
    let page_size = usize::from(u16::from_be_bytes([bytes[16], bytes[17]]));
    bytes[page_size..].fill(0xAA);
    std::fs::write(&target, &bytes).unwrap();

    let report = manager.restore_key(&key, &target, &force()).await.unwrap();
    assert!(report.previous_backup_is_raw);
    let kept = report.previous_backup_path.unwrap();
    assert_eq!(std::fs::read(&kept).unwrap(), bytes);
    assert_eq!(count(&target, "marker").await, 1);

    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn without_a_safety_copy_a_restore_keeps_nothing() {
    let root = super::tests::temp_dir("safety-no-copy");
    let (manager, key) = manager_with_snapshot(&root).await;
    let target = root.join("replaced.db");
    let mut conn = open(&target).await;
    sqlx::query("CREATE TABLE t (x INTEGER)")
        .execute(&mut conn)
        .await
        .unwrap();
    conn.close().await.unwrap();

    let report = manager
        .restore_key(&key, &target, &force().with_keep_previous_backup(false))
        .await
        .unwrap();
    assert_eq!(report.previous_backup_path, None);
    assert!(!report.previous_backup_is_raw);
    assert_eq!(count(&target, "marker").await, 1);
    assert_eq!(
        std::fs::read_dir(&root)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().contains("pre-restore"))
            .count(),
        0
    );

    let _ = std::fs::remove_dir_all(root);
}

#[cfg(unix)]
#[tokio::test]
async fn restored_file_keeps_the_previous_permissions() {
    use std::os::unix::fs::PermissionsExt;

    let root = super::tests::temp_dir("safety-mode");
    let (manager, key) = manager_with_snapshot(&root).await;
    let target = root.join("shared.db");
    let mut conn = open(&target).await;
    sqlx::query("CREATE TABLE t (x INTEGER)")
        .execute(&mut conn)
        .await
        .unwrap();
    conn.close().await.unwrap();
    std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o640)).unwrap();

    let report = manager.restore_key(&key, &target, &force()).await.unwrap();
    let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&target), 0o640);
    // The safety copy is never more readable than the file it copies.
    assert_eq!(mode(&report.previous_backup_path.unwrap()), 0o640);

    let fresh = root.join("fresh.db");
    manager.restore_key(&key, &fresh, &force()).await.unwrap();
    assert_eq!(mode(&fresh), 0o600);

    let _ = std::fs::remove_dir_all(root);
}

/// Links `at` to `to`; `false` where Windows does not allow it.
fn link_file(to: &Path, at: &Path) -> bool {
    #[cfg(unix)]
    std::os::unix::fs::symlink(to, at).unwrap();
    #[cfg(windows)]
    if let Err(error) = std::os::windows::fs::symlink_file(to, at) {
        eprintln!("skipped: no symbolic links here: {error}");
        return false;
    }
    true
}

/// A release directory whose `app.db` links to a shared database.
#[tokio::test]
async fn a_restore_through_a_link_replaces_the_database_behind_it() {
    let root = super::tests::temp_dir("safety-link");
    let (manager, key) = manager_with_snapshot(&root).await;
    let (shared, release) = (root.join("shared"), root.join("release"));
    std::fs::create_dir_all(&shared).unwrap();
    std::fs::create_dir_all(&release).unwrap();
    let database = shared.join("app.db");
    let link = release.join("app.db");
    let to = Path::new("..").join("shared").join("app.db");
    if !link_file(&to, &link) {
        return;
    }

    // Committed rows that are only in the `-wal` beside the shared database.
    let live = root.join("live.db");
    let mut conn = open(&live).await;
    for statement in [
        "PRAGMA journal_mode = WAL",
        "PRAGMA wal_autocheckpoint = 0",
        "CREATE TABLE orders (id INTEGER PRIMARY KEY)",
        "INSERT INTO orders (id) VALUES (1), (2)",
    ] {
        sqlx::query(sqlx::AssertSqlSafe(statement))
            .execute(&mut conn)
            .await
            .unwrap();
    }
    std::fs::copy(&live, &database).unwrap();
    std::fs::copy(sidecar(&live, "-wal"), sidecar(&database, "-wal")).unwrap();
    conn.close().await.unwrap();

    let report = manager.restore_key(&key, &link, &force()).await.unwrap();

    assert_eq!(report.target_path, link);
    assert_eq!(std::fs::read_link(&link).unwrap(), to);
    assert_eq!(count(&database, "marker").await, 1);
    let kept = report.previous_backup_path.unwrap();
    assert_eq!(
        kept.parent().unwrap(),
        std::fs::canonicalize(&shared).unwrap()
    );
    assert_eq!(count(&kept, "orders").await, 2);
    // Nothing but the link in the release directory, and no temporary file.
    let names = |dir: &Path| {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    };
    assert_eq!(names(&release), ["app.db"]);
    let kept_name = kept.file_name().unwrap().to_string_lossy().into_owned();
    assert_eq!(names(&shared), ["app.db".to_string(), kept_name]);

    let _ = std::fs::remove_dir_all(root);
}

/// A link that leads nowhere is not a missing database.
#[tokio::test]
async fn a_restore_refuses_a_link_that_leads_nowhere() {
    let root = super::tests::temp_dir("safety-dangling");
    let (manager, key) = manager_with_snapshot(&root).await;
    let link = root.join("app.db");
    if !link_file(Path::new("missing.db"), &link) {
        return;
    }

    let result = manager.restore_key(&key, &link, &force()).await;
    assert!(
        matches!(result, Err(SqliteBackupError::TargetExists(_))),
        "{result:?}"
    );
    assert!(std::fs::read_link(&link).is_ok());
    assert!(!root.join("missing.db").exists());

    let _ = std::fs::remove_dir_all(root);
}

/// Both ways of keeping the replaced database write under another name first:
/// with that name taken, neither can start, and nothing has the final name.
#[tokio::test]
async fn an_unfinished_safety_copy_never_has_the_final_name() {
    let root = super::tests::temp_dir("safety-partial");
    let database = root.join("app.db");
    let mut conn = open(&database).await;
    sqlx::query("CREATE TABLE t (x INTEGER)")
        .execute(&mut conn)
        .await
        .unwrap();
    let copy = root.join("app.db.pre-restore-x.bak");
    let partial = sidecar(&copy, ".partial");

    std::fs::write(&partial, b"taken").unwrap();
    let vacuumed = super::previous::vacuum_into(&mut conn, &database, &copy).await;
    assert!(vacuumed.is_err());
    assert!(!copy.exists());

    std::fs::write(&partial, b"taken").unwrap();
    assert!(super::previous::copy_files(&database, &copy).is_err());
    assert!(!copy.exists());

    // Free again, each gives a complete copy its final name.
    let _ = std::fs::remove_file(&partial);
    super::previous::vacuum_into(&mut conn, &database, &copy)
        .await
        .unwrap();
    assert!(copy.exists() && !partial.exists());
    std::fs::remove_file(&copy).unwrap();
    conn.close().await.unwrap();
    super::previous::copy_files(&database, &copy).unwrap();
    assert!(copy.exists() && !partial.exists());

    let _ = std::fs::remove_dir_all(root);
}
