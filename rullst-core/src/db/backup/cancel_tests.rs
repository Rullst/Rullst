//! Cancelled backups and restores of streamed snapshots (#995): no partial
//! snapshot a restore would accept, no half-written database, no temporary
//! file left behind.

use super::streaming_tests::{database, manager, manager_with_chunk, names, scalar, settle};
use super::*;
use std::path::Path;
use std::time::Duration;

/// A backup cancelled at any point leaves no partial snapshot: every stored
/// `.db` object either has metadata matching its bytes, or has none and a
/// restore refuses it. No temporary object or staging directory remains,
/// and the latest listed snapshot restores.
#[tokio::test]
async fn a_cancelled_backup_leaves_no_snapshot_a_restore_would_accept() {
    let root = super::tests::temp_dir("stream-cancel-backup");
    let source = root.join("app.db");
    database(&source, 128).await;
    let manager = manager(&root, 64 * 1024 * 1024);
    let complete = manager.backup_sqlite_file(&source).await.unwrap();

    for micros in [0_u64, 100, 500, 2_000, 5_000, 10_000, 20_000, 50_000] {
        let _ = tokio::time::timeout(
            Duration::from_micros(micros),
            manager.backup_sqlite_file(&source),
        )
        .await;
        let prefix_dir = root.join("backups/backups/sqlite");
        assert!(
            settle(&prefix_dir, ".rullst-put-").await.is_empty(),
            "after {micros} µs"
        );
        // On Windows a directory SQLite still writes into cannot be removed
        // when the backup is dropped; a later run removes it after a day.
        #[cfg(not(windows))]
        assert!(
            settle(&root.join("staging"), "rullst-sqlite-backup-")
                .await
                .is_empty(),
            "after {micros} µs"
        );
        for name in names(&prefix_dir) {
            let Some(stem) = name.strip_suffix(".db") else {
                continue;
            };
            let key = format!("backups/sqlite/{stem}.db");
            let bytes = std::fs::read(prefix_dir.join(&name)).unwrap();
            match manager.storage().get(&format!("{key}.meta.json")).await {
                Ok(meta) => {
                    let meta: SqliteBackupRecord = serde_json::from_slice(&meta).unwrap();
                    assert_eq!(meta.size_bytes, bytes.len() as u64, "{name}");
                    assert_eq!(meta.sha256, snapshot::sha256_hex(&bytes), "{name}");
                }
                Err(_) => {
                    let target = root.join(format!("refused-{micros}.db"));
                    assert!(matches!(
                        manager
                            .restore_key(&key, &target, &SqliteRestoreOptions::new())
                            .await,
                        Err(SqliteBackupError::IntegrityCheckFailed(_))
                    ));
                    assert!(!target.exists());
                }
            }
        }
    }
    let latest = manager.list_backups().await.unwrap();
    assert!(
        latest
            .iter()
            .any(|record| record.object_key == complete.object_key)
    );
    let target = root.join("latest.db");
    manager
        .restore_latest(&target, &SqliteRestoreOptions::new())
        .await
        .unwrap();
    assert_eq!(scalar(&target, "SELECT COUNT(*) FROM blobs").await, 128);
    let _ = std::fs::remove_dir_all(root);
}

/// A restore cancelled at any point leaves the database it would replace
/// either untouched (with its `-wal`) or replaced by the complete snapshot,
/// never a partly written file, and no temporary file beside it.
#[tokio::test]
async fn a_cancelled_restore_never_leaves_a_half_written_database() {
    let root = super::tests::temp_dir("stream-cancel-restore");
    let source = root.join("source.db");
    database(&source, 128).await;
    let manager = manager(&root, 64 * 1024 * 1024);
    let record = manager.backup_sqlite_file(&source).await.unwrap();

    let target_dir = root.join("live");
    std::fs::create_dir_all(&target_dir).unwrap();
    let target = target_dir.join("app.db");
    let mut replaced = 0;
    for (attempt, micros) in [
        0_u64, 100, 500, 2_000, 5_000, 10_000, 20_000, 50_000, 200_000, 60_000_000,
    ]
    .into_iter()
    .enumerate()
    {
        let _ = std::fs::remove_file(&target);
        database(&target, 3).await;
        let original = std::fs::read(&target).unwrap();
        let outcome = tokio::time::timeout(
            Duration::from_micros(micros),
            manager.restore_key(
                &record.object_key,
                &target,
                &SqliteRestoreOptions::new()
                    .with_overwrite_existing(true)
                    .with_keep_previous_backup(false),
            ),
        )
        .await;
        let left = settle(&target_dir, ".rullst-restore-").await;
        assert!(left.is_empty(), "attempt {attempt}: {left:?}");
        let now = std::fs::read(&target).unwrap();
        if now == original {
            assert!(outcome.is_err(), "attempt {attempt} reported success");
        } else {
            replaced += 1;
            assert!(now.starts_with(snapshot::SQLITE_MAGIC));
            assert_eq!(scalar(&target, "SELECT COUNT(*) FROM blobs").await, 128);
        }
    }
    // The last wait (60 s) lets the restore finish even on a slow runner.
    assert!(replaced >= 1);
    let _ = std::fs::remove_dir_all(root);
}

/// Size of the first file in `dir` whose name starts with `prefix`.
fn partial(dir: &Path, prefix: &str) -> Option<u64> {
    names(dir)
        .into_iter()
        .find(|name| name.starts_with(prefix))
        .and_then(|name| std::fs::metadata(dir.join(name)).ok())
        .map(|metadata| metadata.len())
}

/// Runs `task` until a file starting with `prefix` appears in `dir` with
/// part of its `full` bytes written, then aborts it there. Returns whether
/// it was caught mid-transfer.
async fn abort_mid_transfer<T: Send + 'static>(
    task: tokio::task::JoinHandle<T>,
    dir: &Path,
    prefix: &str,
    full: u64,
) -> bool {
    for _ in 0..20_000 {
        if task.is_finished() {
            return false;
        }
        if partial(dir, prefix).is_some_and(|len| len > 0 && len < full) {
            task.abort();
            let _ = task.await;
            return true;
        }
        tokio::time::sleep(Duration::from_micros(100)).await;
    }
    task.abort();
    false
}

/// Cancelled while the snapshot is being copied into storage (the upload)
/// and while it is being downloaded beside the database (the restore): the
/// partial copy is removed and nothing else changes.
#[tokio::test]
async fn transfers_cancelled_mid_copy_remove_their_partial_file() {
    let root = super::tests::temp_dir("stream-mid-copy");
    let source = root.join("app.db");
    database(&source, 256).await;
    let manager = manager_with_chunk(&root, 64 * 1024 * 1024, 256);
    let record = manager.backup_sqlite_file(&source).await.unwrap();
    let prefix_dir = root.join("backups/backups/sqlite");

    let mut caught_upload = false;
    for _ in 0..5 {
        let task = tokio::spawn({
            let (manager, source) = (manager.clone(), source.clone());
            async move { manager.backup_sqlite_file(&source).await }
        });
        if abort_mid_transfer(task, &prefix_dir, ".rullst-put-", record.size_bytes).await {
            caught_upload = true;
            break;
        }
    }
    assert!(caught_upload, "never caught an upload in progress");
    assert!(settle(&prefix_dir, ".rullst-put-").await.is_empty());
    // The cancelled copy stopped before its rename: only the complete first
    // snapshot is stored, with its metadata and the index.
    tokio::time::sleep(Duration::from_millis(200)).await;
    let stored: Vec<String> = names(&prefix_dir)
        .into_iter()
        .filter(|name| name.ends_with(".db"))
        .collect();
    assert_eq!(stored.len(), 1, "{stored:?}");
    assert_eq!(manager.list_backups().await.unwrap().len(), 1);

    let live = root.join("live");
    std::fs::create_dir_all(&live).unwrap();
    let target = live.join("app.db");
    database(&target, 3).await;
    let original = std::fs::read(&target).unwrap();
    let mut caught_download = false;
    for _ in 0..5 {
        let task = tokio::spawn({
            let (manager, key, target) =
                (manager.clone(), record.object_key.clone(), target.clone());
            async move {
                manager
                    .restore_key(
                        &key,
                        &target,
                        &SqliteRestoreOptions::new().with_overwrite_existing(true),
                    )
                    .await
            }
        });
        if abort_mid_transfer(task, &live, ".rullst-restore-", record.size_bytes).await {
            caught_download = true;
            break;
        }
    }
    assert!(caught_download, "never caught a download in progress");
    let left = settle(&live, ".rullst-restore-").await;
    assert!(left.is_empty(), "{left:?}");
    assert_eq!(std::fs::read(&target).unwrap(), original);
    assert_eq!(scalar(&target, "SELECT COUNT(*) FROM blobs").await, 3);
    let _ = std::fs::remove_dir_all(root);
}
