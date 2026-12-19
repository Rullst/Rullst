//! Puts a staged, verified database at the restore target.
//!
//! The target's `-wal`, `-shm` and `-journal` files belong to the database
//! being replaced (or, beside a missing database, to none), and SQLite would
//! apply a leftover `-wal` to the restored file. They are first renamed
//! aside, to `.rullst-restore-<id>.old-wal` and so on in the same directory,
//! and the directory is synced. Then the staged file, already synced, takes
//! the target's name and the directory is synced again; only then are the
//! files set aside removed. When the restore replaces a database, the staged
//! file is renamed over it (one atomic step on one filesystem). When the
//! target did not exist, the staged file is hard-linked to the target name,
//! which fails if a file appeared there meanwhile (an application that
//! started during the download): the restore then fails with
//! [`SqliteBackupError::TargetExists`] and that file is left alone. Where
//! hard links are not supported, the target name is checked just before an
//! ordinary rename.
//!
//! If a step fails, the files set aside are renamed back and the error says
//! the previous database was left in place (or names any file that could not
//! be put back). A process killed between the two renames leaves the
//! replaced database's files under the `.rullst-restore-<id>.old-*` names:
//! rename them back (`<database>-wal`, …) before starting the application if
//! the database was not replaced, and delete them otherwise. Everything here
//! runs off the async runtime threads.

use super::SqliteBackupError;
use super::restore::{SIDECARS, restore_parent_dir, with_suffix};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// The filesystem operations an install performs, so tests can make one fail.
pub(super) trait InstallFs {
    fn rename(&self, from: &Path, to: &Path) -> std::io::Result<()>;
    fn hard_link(&self, from: &Path, to: &Path) -> std::io::Result<()>;
    fn exists(&self, path: &Path) -> bool;
    fn sync_dir(&self, dir: &Path) -> std::io::Result<()>;
}

/// The real filesystem.
pub(super) struct RealFs;

impl InstallFs for RealFs {
    fn rename(&self, from: &Path, to: &Path) -> std::io::Result<()> {
        std::fs::rename(from, to)
    }

    fn hard_link(&self, from: &Path, to: &Path) -> std::io::Result<()> {
        std::fs::hard_link(from, to)
    }

    fn exists(&self, path: &Path) -> bool {
        std::fs::symlink_metadata(path).is_ok()
    }

    // Durability across a power loss is not observable in a test.
    #[cfg_attr(mutants, mutants::skip)]
    fn sync_dir(&self, dir: &Path) -> std::io::Result<()> {
        // Windows cannot open a directory to sync it.
        #[cfg(unix)]
        std::fs::File::open(dir)?.sync_all()?;
        #[cfg(not(unix))]
        let _ = dir;
        Ok(())
    }
}

/// Installs `staged` at `target`, over the existing file when `replace`;
/// `id` names the files set aside.
pub(super) async fn install(
    staged: &Path,
    target: &Path,
    id: &str,
    replace: bool,
) -> Result<(), SqliteBackupError> {
    let (staged, target, id) = (staged.to_path_buf(), target.to_path_buf(), id.to_string());
    tokio::task::spawn_blocking(move || install_with(&RealFs, &staged, &target, &id, replace))
        .await
        .map_err(|error| SqliteBackupError::Io(format!("install task failed: {error}")))?
}

/// [`install`] on the given filesystem.
pub(super) fn install_with(
    fs: &impl InstallFs,
    staged: &Path,
    target: &Path,
    id: &str,
    replace: bool,
) -> Result<(), SqliteBackupError> {
    let parent = restore_parent_dir(target);
    let left = "the previous database was left in place";
    let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
    for suffix in SIDECARS {
        let sidecar = with_suffix(target, suffix);
        let aside = parent.join(format!(".rullst-restore-{id}.old{suffix}"));
        match fs.rename(&sidecar, &aside) {
            Ok(()) => moved.push((sidecar, aside)),
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => {
                let back = put_back(fs, &moved);
                return Err(SqliteBackupError::Io(format!(
                    "set aside the replaced database's `{suffix}` file: {error}; {left}{back}"
                )));
            }
        }
    }
    if !moved.is_empty()
        && let Err(error) = fs.sync_dir(parent)
    {
        let back = put_back(fs, &moved);
        return Err(SqliteBackupError::Io(format!(
            "sync the directory after setting aside the replaced database's files: {error}; {left}{back}"
        )));
    }

    if let Err(error) = place(fs, staged, target, replace) {
        let back = put_back(fs, &moved);
        return Err(match error {
            Placed::Appeared if back.is_empty() => {
                SqliteBackupError::TargetExists(target.to_string_lossy().into_owned())
            }
            Placed::Appeared => SqliteBackupError::Io(format!(
                "a database appeared at {} during the restore and was left alone{back}",
                target.display()
            )),
            Placed::Failed(error) => SqliteBackupError::Io(format!(
                "install restored SQLite database: {error}; {left}{back}"
            )),
        });
    }

    if let Err(error) = fs.sync_dir(parent) {
        let kept: Vec<String> = moved
            .iter()
            .map(|(_, aside)| aside.display().to_string())
            .collect();
        return Err(SqliteBackupError::Io(format!(
            "restored SQLite database installed, but syncing its directory failed: {error}; \
             the replaced database's files were kept as [{}]: delete them once the restored \
             database is confirmed",
            kept.join(", ")
        )));
    }
    for (_, aside) in &moved {
        // A file left here is never read by SQLite: its name is not the
        // database's name plus a suffix.
        let _ = std::fs::remove_file(aside);
    }
    Ok(())
}

/// Why the staged file did not take the target's name.
enum Placed {
    /// A file appeared at a target that did not exist.
    Appeared,
    Failed(std::io::Error),
}

/// Gives the staged file the target's name: over the existing file when
/// `replace`, otherwise only if nothing is there.
fn place(fs: &impl InstallFs, staged: &Path, target: &Path, replace: bool) -> Result<(), Placed> {
    if replace {
        return fs.rename(staged, target).map_err(Placed::Failed);
    }
    match fs.hard_link(staged, target) {
        Ok(()) => {
            // The target is a second name of the staged file; the staged
            // name is removed by the caller's guard if this fails.
            let _ = std::fs::remove_file(staged);
            Ok(())
        }
        Err(error) if error.kind() == ErrorKind::AlreadyExists => Err(Placed::Appeared),
        // No hard links here (some network or FAT filesystems): check the
        // name just before the rename.
        Err(_) if fs.exists(target) => Err(Placed::Appeared),
        Err(_) => fs.rename(staged, target).map_err(Placed::Failed),
    }
}

/// Renames the files set aside back; describes any that could not be.
fn put_back(fs: &impl InstallFs, moved: &[(PathBuf, PathBuf)]) -> String {
    let failures: Vec<String> = moved
        .iter()
        .rev()
        .filter_map(|(original, aside)| {
            fs.rename(aside, original).err().map(|error| {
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
