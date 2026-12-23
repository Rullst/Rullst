//! Privacy of the `VACUUM INTO` staging copy.

use super::*;
use std::time::{Duration, SystemTime};

#[tokio::test]
async fn each_run_stages_in_a_new_private_directory() {
    let root = super::tests::temp_dir("staging-dir");
    // Another run, in progress, is not stale.
    let running = root.join("rullst-sqlite-backup-running");
    std::fs::create_dir(&running).unwrap();

    let staging = staging::create(Some(&root)).await.unwrap();
    let dir = staging.snapshot_path().parent().unwrap().to_path_buf();
    assert_eq!(dir.parent(), Some(root.as_path()));
    assert_eq!(staging.id().len(), 32);
    assert_eq!(
        dir.file_name().unwrap().to_string_lossy(),
        format!("rullst-sqlite-backup-{}", staging.id())
    );
    assert_eq!(staging.snapshot_path().file_name().unwrap(), "snapshot.db");
    assert!(dir.is_dir());
    assert!(!staging.snapshot_path().exists());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&dir).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
    }
    std::fs::write(staging.snapshot_path(), b"copy").unwrap();
    drop(staging);
    assert!(!dir.exists());
    assert!(running.is_dir());

    let _ = std::fs::remove_dir_all(root);
}

/// SQLite can still add files after a backup was cancelled, so the first
/// removal fails. Here the directory refuses the removal of its file until it
/// gets its write permission back.
#[cfg(unix)]
#[tokio::test]
async fn a_directory_that_cannot_be_removed_yet_is_removed_later() {
    use std::os::unix::fs::PermissionsExt;
    let root = super::tests::temp_dir("staging-retry");
    let staging = staging::create(Some(&root)).await.unwrap();
    let dir = staging.dir().to_path_buf();
    std::fs::write(staging.snapshot_path(), b"copy").unwrap();
    let mode = |mode| std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(mode));
    mode(0o500).unwrap();
    // Root ignores the mode.
    let refused = std::fs::write(dir.join("probe"), b"").is_err();
    drop(staging);
    if refused {
        assert!(dir.exists());
        // Longer than the first waits, so more than one repetition fails.
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(dir.exists());
        mode(0o700).unwrap();
    }
    for _ in 0..1000 {
        if !dir.exists() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(!dir.exists());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn stale_entries_of_killed_runs_are_removed_and_nothing_else() {
    let root = super::tests::temp_dir("staging-stale");
    let killed = root.join("rullst-sqlite-backup-killed");
    std::fs::create_dir(&killed).unwrap();
    std::fs::write(killed.join("snapshot.db"), b"copy").unwrap();
    // Earlier versions staged the file directly in the staging directory.
    let old_layout = root.join("rullst-sqlite-backup-0123abcd.db");
    std::fs::write(&old_layout, b"copy").unwrap();
    let unrelated = root.join("unrelated.db");
    std::fs::write(&unrelated, b"keep").unwrap();
    #[cfg(unix)]
    let (outside, link) = {
        let outside = super::tests::temp_dir("staging-outside");
        std::fs::write(outside.join("keep.db"), b"keep").unwrap();
        let link = root.join("rullst-sqlite-backup-link");
        std::os::unix::fs::symlink(&outside, &link).unwrap();
        (outside, link)
    };

    let hour = Duration::from_secs(3600);
    staging::remove_stale(&root, SystemTime::now().checked_sub(hour).unwrap());
    assert!(killed.exists() && old_layout.exists() && unrelated.exists());

    // An entry modified exactly at the cutoff is not older than it.
    let modified = std::fs::metadata(&old_layout).unwrap().modified().unwrap();
    staging::remove_stale(&root, modified);
    assert!(old_layout.exists());

    staging::remove_stale(&root, SystemTime::now() + hour);
    assert!(!killed.exists());
    assert!(!old_layout.exists());
    assert!(unrelated.exists());
    #[cfg(unix)]
    {
        assert!(std::fs::symlink_metadata(&link).is_ok());
        assert!(outside.join("keep.db").exists());
        let _ = std::fs::remove_dir_all(outside);
    }

    let _ = std::fs::remove_dir_all(root);
}

#[cfg(all(
    unix,
    feature = "storage-s3",
    any(
        feature = "strict-sqlite",
        feature = "drivers-all",
        feature = "queue-sqlite"
    )
))]
#[tokio::test]
async fn staged_snapshot_is_not_readable_by_other_users_while_it_uploads() {
    use crate::storage::cloud::{CloudCredentials, CloudStorageConfig};
    use axum::{Router, extract::State, http::StatusCode, routing::any};
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};

    type Seen = Arc<Mutex<Vec<(PathBuf, u32)>>>;

    // Every entry below `root`, with its permission bits.
    fn walk(root: &Path, out: &mut Vec<(PathBuf, u32)>) {
        for entry in std::fs::read_dir(root).unwrap().filter_map(Result::ok) {
            let path = entry.path();
            let meta = std::fs::symlink_metadata(&path).unwrap();
            out.push((path.clone(), meta.permissions().mode() & 0o777));
            if meta.is_dir() {
                walk(&path, out);
            }
        }
    }

    async fn upload(
        State((staging, seen)): State<(PathBuf, Seen)>,
        method: axum::http::Method,
    ) -> StatusCode {
        match method {
            axum::http::Method::PUT => {
                let mut entries = Vec::new();
                walk(&staging, &mut entries);
                seen.lock().unwrap().extend(entries);
                StatusCode::OK
            }
            axum::http::Method::DELETE => StatusCode::NO_CONTENT,
            _ => StatusCode::NOT_FOUND,
        }
    }

    let root = super::tests::temp_dir("staging-private");
    let staging = root.join("staging");
    let db_path = root.join("app.db");
    let pool = super::tests::init_sqlite_pool_at(&db_path).await;
    sqlx::query("CREATE TABLE secrets (value TEXT NOT NULL)")
        .execute(&pool)
        .await
        .unwrap();
    pool.close().await;

    let seen: Seen = Arc::default();
    std::fs::create_dir_all(&staging).unwrap();
    std::fs::set_permissions(&staging, std::fs::Permissions::from_mode(0o755)).unwrap();
    let app = Router::new()
        .route("/{*path}", any(upload))
        .with_state((staging.clone(), seen.clone()));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let storage = Storage::s3("app-backups", "us-east-1")
        .with_cloud_config(
            CloudStorageConfig::new(
                CloudCredentials::new("AKIDLOOPBACK", "loopback-secret").unwrap(),
            )
            .with_loopback_test_endpoint(format!("http://{addr}"))
            .unwrap(),
        )
        .unwrap();
    let manager = SqliteBackupManager::new(
        storage,
        SqliteBackupConfig::new()
            .with_max_backup_bytes(1024 * 1024)
            .with_staging_dir(&staging),
    )
    .unwrap();
    manager.backup_sqlite_file(&db_path).await.unwrap();
    server.abort();

    let seen = seen.lock().unwrap().clone();
    let staged: Vec<_> = seen
        .iter()
        .filter(|(path, _)| path.extension().is_some_and(|ext| ext == "db"))
        .collect();
    assert!(
        !staged.is_empty(),
        "the upload saw no staged snapshot: {seen:?}"
    );
    for (file, file_mode) in staged {
        // A file is private when it, or a directory between the staging
        // directory and it, grants nothing to group and others.
        let guarded = file
            .ancestors()
            .skip(1)
            .take_while(|dir| *dir != staging.as_path())
            .any(|dir| {
                seen.iter()
                    .any(|(path, mode)| path == dir && mode & 0o077 == 0)
            });
        assert!(
            file_mode & 0o077 == 0 || guarded,
            "staged snapshot {file:?} (mode {file_mode:o}) is readable by other users: {seen:?}"
        );
    }
    // Nothing is left behind after the run.
    assert_eq!(std::fs::read_dir(&staging).unwrap().count(), 0);

    let _ = std::fs::remove_dir_all(root);
}

/// The size limit is checked from the staged file's metadata, before the
/// snapshot is read into memory: an unreadable file over the
/// limit is refused for its size, not for the failed read.
#[cfg(unix)]
#[tokio::test]
async fn staged_snapshot_size_is_checked_before_it_is_read() {
    use std::os::unix::fs::PermissionsExt;

    let root = super::tests::temp_dir("staging-size");
    let staged = root.join("snapshot.db");
    let mut payload = vec![0u8; 64];
    payload[..16].copy_from_slice(snapshot::SQLITE_MAGIC);
    std::fs::write(&staged, &payload).unwrap();
    std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o000)).unwrap();

    let manager = SqliteBackupManager::new(
        Storage::local(root.join("backups").to_string_lossy()),
        SqliteBackupConfig::new().with_max_backup_bytes(63),
    )
    .unwrap();
    let result = snapshot::finalize_snapshot(&manager, &staged, "abcdef12", None).await;
    std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(
        result,
        Err(SqliteBackupError::SizeLimit {
            actual_bytes: 64,
            max_bytes: 63
        })
    );

    let _ = std::fs::remove_dir_all(root);
}
