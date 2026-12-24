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
//! Such an application also has its own `-wal` beside its new database, which
//! must not be taken for a leftover. When the target did not exist and there
//! are leftovers, an empty directory therefore takes the target's name while
//! they are renamed: it cannot be created over a database, and SQLite cannot
//! create one over it. It is removed just before the staged file is linked.
//! A database that appears in between is new and has no leftovers beside it;
//! they are then kept under their `.old-*` names, which the error gives.
//!
//! If a step fails, the files set aside are renamed back and the error says
//! the previous database was left in place (or names any file that could not
//! be put back). A process killed between the two renames leaves the
//! replaced database's files under the `.rullst-restore-<id>.old-*` names:
//! rename them back (`<database>-wal`, …) before starting the application if
//! the database was not replaced, and delete them otherwise. One killed while
//! the empty directory holds the target's name leaves it there: delete it.
//! Everything here runs off the async runtime threads.

use super::SqliteBackupError;
use super::restore::{SIDECARS, restore_parent_dir, with_suffix};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// The filesystem operations an install performs, so tests can make one fail.
pub(super) trait InstallFs {
    fn rename(&self, from: &Path, to: &Path) -> std::io::Result<()>;
    fn hard_link(&self, from: &Path, to: &Path) -> std::io::Result<()>;
    fn exists(&self, path: &Path) -> bool;
    fn create_dir(&self, path: &Path) -> std::io::Result<()>;
    fn remove_dir(&self, path: &Path) -> std::io::Result<()>;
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

    fn create_dir(&self, path: &Path) -> std::io::Result<()> {
        std::fs::create_dir(path)
    }

    fn remove_dir(&self, path: &Path) -> std::io::Result<()> {
        std::fs::remove_dir(path)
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
    let moved = if replace {
        set_aside(fs, target, id)
            .map_err(|failure| failure.put_back(fs, "the previous database was left in place"))?
    } else {
        set_leftovers_aside(fs, target, id)?
    };

    if let Err(error) = place(fs, staged, target, replace) {
        return Err(match error {
            Placed::Failed(error) if replace => SetAsideFailed {
                step: "install restored SQLite database".to_string(),
                error,
                moved,
            }
            .put_back(fs, "the previous database was left in place"),
            Placed::Failed(error) => {
                let failure = SetAsideFailed {
                    step: "install restored SQLite database".to_string(),
                    error,
                    moved,
                };
                put_leftovers_back(fs, target, failure)
            }
            Placed::Appeared if moved.is_empty() => target_exists(target),
            Placed::Appeared => SqliteBackupError::Io(format!(
                "a database appeared at {} during the restore and was left alone; {}",
                target.display(),
                kept_aside(&moved)
            )),
        });
    }

    if let Err(error) = fs.sync_dir(parent) {
        return Err(SqliteBackupError::Io(format!(
            "restored SQLite database installed, but syncing its directory failed: {error}; \
             the replaced database's files were kept as [{}]: delete them once the restored \
             database is confirmed",
            aside_names(&moved)
        )));
    }
    for (_, aside) in &moved {
        // A file left here is never read by SQLite: its name is not the
        // database's name plus a suffix.
        let _ = std::fs::remove_file(aside);
    }
    Ok(())
}

/// The files renamed aside: each original name and its name now.
type Moved = Vec<(PathBuf, PathBuf)>;

/// A step that failed, with the files set aside until then.
struct SetAsideFailed {
    step: String,
    error: std::io::Error,
    moved: Moved,
}

impl SetAsideFailed {
    /// Renames the files back; `state` says what that leaves.
    fn put_back(self, fs: &impl InstallFs, state: &str) -> SqliteBackupError {
        let back = put_back(fs, &self.moved);
        SqliteBackupError::Io(format!("{}: {}; {state}{back}", self.step, self.error))
    }
}

/// Renames the target's sidecar files aside and syncs the directory if there
/// were any.
fn set_aside(fs: &impl InstallFs, target: &Path, id: &str) -> Result<Moved, SetAsideFailed> {
    let parent = restore_parent_dir(target);
    let mut moved = Moved::new();
    for suffix in SIDECARS {
        let sidecar = with_suffix(target, suffix);
        let aside = parent.join(format!(".rullst-restore-{id}.old{suffix}"));
        match fs.rename(&sidecar, &aside) {
            Ok(()) => moved.push((sidecar, aside)),
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => {
                return Err(SetAsideFailed {
                    step: format!("set aside the replaced database's `{suffix}` file"),
                    error,
                    moved,
                });
            }
        }
    }
    if !moved.is_empty()
        && let Err(error) = fs.sync_dir(parent)
    {
        return Err(SetAsideFailed {
            step: "sync the directory after setting aside the replaced database's files"
                .to_string(),
            error,
            moved,
        });
    }
    Ok(moved)
}

const NOTHING_RESTORED: &str = "nothing was restored";

/// [`set_aside`] for files beside a missing database, while an empty
/// directory holds its name. Without such files nothing is done: any that
/// appear from here on belong to a database that appeared first.
fn set_leftovers_aside(
    fs: &impl InstallFs,
    target: &Path,
    id: &str,
) -> Result<Moved, SqliteBackupError> {
    if !SIDECARS
        .iter()
        .any(|suffix| fs.exists(&with_suffix(target, suffix)))
    {
        return Ok(Moved::new());
    }
    if let Err(error) = fs.create_dir(target) {
        return Err(if fs.exists(target) {
            target_exists(target)
        } else {
            SqliteBackupError::Io(format!("reserve the database's name: {error}"))
        });
    }
    let moved = match set_aside(fs, target, id) {
        Ok(moved) => moved,
        Err(failure) => {
            let error = failure.put_back(fs, NOTHING_RESTORED);
            let _ = fs.remove_dir(target);
            return Err(error);
        }
    };
    match fs.remove_dir(target) {
        Ok(()) => Ok(moved),
        Err(error) => Err(SetAsideFailed {
            step: format!("remove the empty directory at {}", target.display()),
            error,
            moved,
        }
        .put_back(fs, NOTHING_RESTORED)),
    }
}

/// Puts the files of a missing database back after the staged file could not
/// take its name, unless a new database appeared there, which they would
/// damage.
fn put_leftovers_back(
    fs: &impl InstallFs,
    target: &Path,
    failure: SetAsideFailed,
) -> SqliteBackupError {
    if failure.moved.is_empty() {
        return failure.put_back(fs, NOTHING_RESTORED);
    }
    if fs.create_dir(target).is_err() {
        return SqliteBackupError::Io(format!(
            "{}: {}; {NOTHING_RESTORED}; {}",
            failure.step,
            failure.error,
            kept_aside(&failure.moved)
        ));
    }
    let error = failure.put_back(fs, NOTHING_RESTORED);
    let _ = fs.remove_dir(target);
    error
}

fn target_exists(target: &Path) -> SqliteBackupError {
    SqliteBackupError::TargetExists(target.to_string_lossy().into_owned())
}

fn kept_aside(moved: &[(PathBuf, PathBuf)]) -> String {
    format!(
        "the files of an earlier database that were beside it were kept as [{}]",
        aside_names(moved)
    )
}

fn aside_names(moved: &[(PathBuf, PathBuf)]) -> String {
    let names: Vec<String> = moved
        .iter()
        .map(|(_, aside)| aside.display().to_string())
        .collect();
    names.join(", ")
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
        // A file appeared at the target (`AlreadyExists`), or there are no
        // hard links here (some network or FAT filesystems) and the name is
        // checked just before the rename.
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
