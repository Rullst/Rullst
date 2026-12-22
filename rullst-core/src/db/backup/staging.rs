//! Private local staging of `VACUUM INTO` snapshots.
//!
//! Each run creates its own directory, `rullst-sqlite-backup-<id>`, inside
//! the staging directory (the configured one, or the system temporary
//! directory). On Unix it is created with mode `0700`, so the complete copy
//! of the database that SQLite writes inside it (with the umask's usual
//! `0644`) is never readable by other users. On Windows it inherits the
//! staging directory's access control list. The directory and its content
//! are removed when the run ends. A cancelled run can leave SQLite writing
//! there, so a removal that fails is repeated in the background. Entries that
//! a killed process left behind are removed by the next run once they are a
//! day old.

use super::SqliteBackupError;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Name prefix of every staging entry a backup run creates.
pub(super) const STAGING_PREFIX: &str = "rullst-sqlite-backup-";
/// Age after which a staging entry belongs to a run that was killed.
const STALE_AFTER: Duration = Duration::from_secs(86_400);
/// First wait before a failed removal is repeated; each wait doubles.
const FIRST_RETRY: Duration = Duration::from_millis(10);
/// Longest wait between two removals.
const LONGEST_RETRY: Duration = Duration::from_secs(5);
/// Repetitions of a failed removal: about an hour at the longest wait. After
/// them, or when the process ends first, [`remove_stale`] does it.
const RETRIES: usize = 720;

/// One run's private directory, removed with its content when dropped.
pub(super) struct StagingDir {
    dir: PathBuf,
    snapshot: PathBuf,
    id: String,
}

impl StagingDir {
    /// This run's directory.
    pub(super) fn dir(&self) -> &Path {
        &self.dir
    }

    /// Where `VACUUM INTO` writes the snapshot.
    pub(super) fn snapshot_path(&self) -> &Path {
        &self.snapshot
    }

    /// Random identifier of this run (32 lowercase hexadecimal digits).
    pub(super) fn id(&self) -> &str {
        &self.id
    }
}

impl Drop for StagingDir {
    fn drop(&mut self) {
        if removed(&self.dir) {
            return;
        }
        let dir = std::mem::take(&mut self.dir);
        // A plain thread: the runtime may be shutting down. If none starts,
        // the next run removes the directory once it is stale.
        let _ = std::thread::Builder::new()
            .name("rullst-backup-staging".to_string())
            .spawn(move || {
                let mut wait = FIRST_RETRY;
                for _ in 0..RETRIES {
                    std::thread::sleep(wait);
                    if removed(&dir) {
                        return;
                    }
                    wait = (wait * 2).min(LONGEST_RETRY);
                }
            });
    }
}

/// Removes `dir` with its content; `false` when something is left. SQLite
/// adding a file meanwhile, or holding one open on Windows, makes it fail.
fn removed(dir: &Path) -> bool {
    match std::fs::remove_dir_all(dir) {
        Ok(()) => true,
        Err(error) => error.kind() == std::io::ErrorKind::NotFound,
    }
}

/// Creates this run's private directory under `root` (default: the system
/// temporary directory), after removing stale entries of killed runs.
pub(super) async fn create(root: Option<&Path>) -> Result<StagingDir, SqliteBackupError> {
    let root = root.map_or_else(std::env::temp_dir, Path::to_path_buf);
    tokio::task::spawn_blocking(move || create_in(&root))
        .await
        .map_err(|error| SqliteBackupError::Io(format!("staging task failed: {error}")))?
}

fn create_in(root: &Path) -> Result<StagingDir, SqliteBackupError> {
    std::fs::create_dir_all(root)
        .map_err(|error| SqliteBackupError::Io(format!("create staging directory: {error}")))?;
    if let Some(cutoff) = SystemTime::now().checked_sub(STALE_AFTER) {
        remove_stale(root, cutoff);
    }
    let id = uuid::Uuid::new_v4().simple().to_string();
    let dir = root.join(format!("{STAGING_PREFIX}{id}"));
    // Only Unix sets a mode on the builder.
    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        // Created private, never widened and narrowed afterwards; `create`
        // fails on any existing entry, a symbolic link included.
        builder.mode(0o700);
    }
    builder.create(&dir).map_err(|error| {
        SqliteBackupError::Io(format!("create private staging directory: {error}"))
    })?;
    let snapshot = dir.join("snapshot.db");
    Ok(StagingDir { dir, snapshot, id })
}

/// Removes the staging entries under `root` last modified before `cutoff`:
/// directories of runs that were killed (and files of earlier versions, which
/// staged the snapshot directly in `root`). Symbolic links, other names and
/// entries that cannot be removed (another user's) are left alone.
pub(super) fn remove_stale(root: &Path, cutoff: SystemTime) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        if !entry
            .file_name()
            .to_string_lossy()
            .starts_with(STAGING_PREFIX)
        {
            continue;
        }
        // `DirEntry::metadata` does not follow a symbolic link.
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if !metadata.modified().is_ok_and(|modified| modified < cutoff) {
            continue;
        }
        let path = entry.path();
        if metadata.is_dir() {
            let _ = std::fs::remove_dir_all(&path);
        } else if metadata.is_file() {
            let _ = std::fs::remove_file(&path);
        }
    }
}
