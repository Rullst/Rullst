//! Binds a backup to the project it was made for and, when the upgrades
//! directory is outside the project, to the user who made it.
use super::restore::{RestoreError, validate_file};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;

/// The run-directory file holding the canonical root of the project backed
/// up, so a target directory shared by several projects cannot restore one
/// project's files into another.
pub(super) const PROJECT_FILE: &str = "project";

/// The largest project record read.
const MAX_PROJECT_BYTES: u64 = 64 * 1024;

fn path_bytes(path: &Path) -> Vec<u8> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        path.as_os_str().as_bytes().to_vec()
    }
    #[cfg(not(unix))]
    {
        path.to_string_lossy().into_owned().into_bytes()
    }
}

/// Records `project_root` in the run directory `run`.
pub(super) fn record(run: &Path, project_root: &Path) -> io::Result<()> {
    fs::write(run.join(PROJECT_FILE), path_bytes(project_root))
}

/// Checks that `backup` was made for the project at `root`. A backup that
/// records no project, made by an earlier release, is accepted only from the
/// project's own `target/rullst-upgrades` (`own`).
pub(super) fn check_project(backup: &Path, root: &Path, own: bool) -> Result<(), RestoreError> {
    if validate_file(backup, Path::new(PROJECT_FILE))?.is_none() {
        return if own {
            Ok(())
        } else {
            Err(RestoreError::Invalid(
                "backup records no project; only a backup in this project's target/rullst-upgrades may omit it",
            ))
        };
    }
    let mut recorded = Vec::new();
    File::open(backup.join(PROJECT_FILE))?
        .take(MAX_PROJECT_BYTES + 1)
        .read_to_end(&mut recorded)?;
    if recorded.len() as u64 > MAX_PROJECT_BYTES {
        return Err(RestoreError::Invalid("project record exceeds 64 KiB"));
    }
    if recorded != path_bytes(root) {
        return Err(RestoreError::Invalid("backup was made for another project"));
    }
    Ok(())
}

/// Checks that `directory`, outside the project, belongs to the current user
/// and is not writable by group or others, so no other account can plant or
/// change a backup there.
#[cfg(unix)]
pub(super) fn check_private(directory: &Path) -> Result<(), RestoreError> {
    use std::os::unix::fs::MetadataExt;
    let metadata = fs::symlink_metadata(directory)?;
    if metadata.uid() != rustix::process::geteuid().as_raw() || metadata.mode() & 0o022 != 0 {
        return Err(RestoreError::Invalid(
            "an upgrades directory outside the project must belong to the current user and not be writable by group or others",
        ));
    }
    Ok(())
}

#[cfg(not(unix))]
pub(super) fn check_private(_directory: &Path) -> Result<(), RestoreError> {
    Ok(())
}

/// Creates `directory`, readable only by the current user on Unix, unless it
/// exists.
pub(super) fn create_private(directory: &Path) -> io::Result<()> {
    #[cfg(unix)]
    let builder = {
        use std::os::unix::fs::DirBuilderExt;
        let mut builder = fs::DirBuilder::new();
        builder.mode(0o700);
        builder
    };
    #[cfg(not(unix))]
    let builder = fs::DirBuilder::new();
    match builder.create(directory) {
        Err(error) if error.kind() != io::ErrorKind::AlreadyExists => Err(error),
        _ => Ok(()),
    }
}
