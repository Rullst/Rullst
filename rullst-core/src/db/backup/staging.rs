//! Private local staging of `VACUUM INTO` snapshots.
//!
//! Each run creates its own directory, `rullst-sqlite-backup-<id>`, inside
//! the staging directory (the configured one, or the system temporary
//! directory). On Unix it is created with mode `0700`, so the complete copy
//! of the database that SQLite writes inside it (with the umask's usual
//! `0644`) is never readable by other users. On Windows it inherits the
//! staging directory's access control list. The directory and its content
//! are removed when the run ends; entries that a killed run left behind are
//! removed by the next run once they are a day old.

use super::SqliteBackupError;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Name prefix of every staging entry a backup run creates.
pub(super) const STAGING_PREFIX: &str = "rullst-sqlite-backup-";
/// Age after which a staging entry belongs to a run that was killed.
const STALE_AFTER: Duration = Duration::from_secs(86_400);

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
        let _ = std::fs::remove_dir_all(&self.dir);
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
