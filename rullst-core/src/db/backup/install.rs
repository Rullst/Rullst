//! Puts a staged, verified database at the restore target.
//!
//! The target's `-wal`, `-shm` and `-journal` files belong to the database
//! being replaced, and SQLite would apply a leftover `-wal` to the restored
//! file. They are first renamed aside, to `.rullst-restore-<id>.old-wal` and
//! so on in the same directory; then the staged file, already synced, is
//! renamed over the target (one atomic step on one filesystem) and the
//! directory is synced on Unix. Only then are the files set aside removed.
//! If the rename fails they are renamed back, so the replaced database is
//! left as it was, and the error says so (or names any file that could not
//! be put back). Everything here runs off the async runtime threads.

use super::SqliteBackupError;
use super::restore::{SIDECARS, restore_parent_dir, with_suffix};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// Installs `staged` at `target`; `id` names the files set aside.
pub(super) async fn install(
    staged: &Path,
    target: &Path,
    id: &str,
) -> Result<(), SqliteBackupError> {
    let (staged, target, id) = (staged.to_path_buf(), target.to_path_buf(), id.to_string());
    tokio::task::spawn_blocking(move || {
        install_with(&staged, &target, &id, |from, to| std::fs::rename(from, to))?;
        sync_parent(&target)
    })
    .await
    .map_err(|error| SqliteBackupError::Io(format!("install task failed: {error}")))?
}

/// [`install`] with the rename used for every step, so tests can make one fail.
pub(super) fn install_with(
    staged: &Path,
    target: &Path,
    id: &str,
    rename: impl Fn(&Path, &Path) -> std::io::Result<()>,
) -> Result<(), SqliteBackupError> {
    let parent = restore_parent_dir(target);
    let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
    for suffix in SIDECARS {
        let sidecar = with_suffix(target, suffix);
        let aside = parent.join(format!(".rullst-restore-{id}.old{suffix}"));
        match rename(&sidecar, &aside) {
            Ok(()) => moved.push((sidecar, aside)),
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => {
                let back = put_back(&moved, &rename);
                return Err(SqliteBackupError::Io(format!(
                    "set aside the replaced database's `{suffix}` file: {error}; \
                     the previous database was left in place{back}"
                )));
            }
        }
    }
    if let Err(error) = rename(staged, target) {
        let back = put_back(&moved, &rename);
        return Err(SqliteBackupError::Io(format!(
            "install restored SQLite database: {error}; the previous database was left in place{back}"
        )));
    }
    for (_, aside) in &moved {
        // A file left here is never read by SQLite: its name is not the
        // database's name plus a suffix.
        let _ = std::fs::remove_file(aside);
    }
    Ok(())
}

/// Renames the files set aside back; describes any that could not be.
fn put_back(
    moved: &[(PathBuf, PathBuf)],
    rename: &impl Fn(&Path, &Path) -> std::io::Result<()>,
) -> String {
    let failures: Vec<String> = moved
        .iter()
        .rev()
        .filter_map(|(original, aside)| {
            rename(aside, original).err().map(|error| {
                format!(
                    "{} could not be renamed back to {}: {error}",
                    aside.display(),
                    original.display()
                )
            })
        })
        .collect();
    if failures.is_empty() {
        String::new()
    } else {
        format!(", but {}", failures.join("; "))
    }
}

/// Makes the rename durable; Windows cannot open a directory to sync it.
// Durability across a power loss is not observable in a test.
#[cfg_attr(mutants, mutants::skip)]
fn sync_parent(target: &Path) -> Result<(), SqliteBackupError> {
    #[cfg(unix)]
    std::fs::File::open(restore_parent_dir(target))
        .and_then(|dir| dir.sync_all())
        .map_err(|error| {
            SqliteBackupError::Io(format!(
                "restored SQLite database installed, but syncing its directory failed: {error}"
            ))
        })?;
    #[cfg(not(unix))]
    let _ = target;
    Ok(())
}
