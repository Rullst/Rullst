//! Installing a restored file over the target, and reading database headers.

use super::install::install_with;
use super::journal::{FileMode, mode_of_header};
use super::snapshot::SQLITE_MAGIC;
use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};

fn sidecar(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

/// A target with a `-wal` and a `-shm`, and a staged file beside it.
fn setup(label: &str) -> (PathBuf, PathBuf, PathBuf) {
    let root = super::tests::temp_dir(label);
    let target = root.join("app.db");
    let staged = root.join(".rullst-restore-abc.tmp");
    std::fs::write(&target, b"old database").unwrap();
    std::fs::write(sidecar(&target, "-wal"), b"old wal frames").unwrap();
    std::fs::write(sidecar(&target, "-shm"), b"old shm").unwrap();
    std::fs::write(&staged, b"restored database").unwrap();
    (root, target, staged)
}

fn names(root: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(root)
        .unwrap()
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn rename(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::rename(from, to)
}

#[test]
fn install_sets_the_old_sidecars_aside_and_removes_them() {
    let (root, target, staged) = setup("install-ok");

    install_with(&staged, &target, "abc", rename).unwrap();

    assert_eq!(std::fs::read(&target).unwrap(), b"restored database");
    assert_eq!(names(&root), vec!["app.db".to_string()]);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_failed_install_leaves_the_replaced_database_and_its_sidecars() {
    let (root, target, staged) = setup("install-fails");

    let error = install_with(&staged, &target, "abc", |from, to| {
        if to == target {
            Err(Error::other("injected failure"))
        } else {
            rename(from, to)
        }
    })
    .unwrap_err()
    .to_string();

    assert!(error.contains("injected failure"), "{error}");
    assert!(
        error.contains("previous database was left in place"),
        "{error}"
    );
    assert!(!error.contains("could not be renamed back"), "{error}");
    assert_eq!(std::fs::read(&target).unwrap(), b"old database");
    assert_eq!(
        std::fs::read(sidecar(&target, "-wal")).unwrap(),
        b"old wal frames"
    );
    assert_eq!(std::fs::read(sidecar(&target, "-shm")).unwrap(), b"old shm");
    assert_eq!(
        names(&root),
        vec![
            ".rullst-restore-abc.tmp",
            "app.db",
            "app.db-shm",
            "app.db-wal"
        ]
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_sidecar_that_cannot_be_set_aside_puts_back_the_earlier_ones() {
    let (root, target, staged) = setup("install-aside-fails");
    let shm = sidecar(&target, "-shm");

    let error = install_with(&staged, &target, "abc", |from, to| {
        if from == shm {
            Err(Error::new(ErrorKind::PermissionDenied, "injected"))
        } else {
            rename(from, to)
        }
    })
    .unwrap_err()
    .to_string();

    assert!(error.contains("`-shm`"), "{error}");
    assert!(
        error.contains("previous database was left in place"),
        "{error}"
    );
    assert_eq!(std::fs::read(&target).unwrap(), b"old database");
    assert_eq!(
        std::fs::read(sidecar(&target, "-wal")).unwrap(),
        b"old wal frames"
    );
    assert_eq!(
        names(&root),
        vec![
            ".rullst-restore-abc.tmp",
            "app.db",
            "app.db-shm",
            "app.db-wal"
        ]
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_sidecar_that_cannot_be_put_back_is_named_and_kept() {
    let (root, target, staged) = setup("install-back-fails");
    let wal = sidecar(&target, "-wal");

    let error = install_with(&staged, &target, "abc", |from, to| {
        if to == target || to == wal {
            Err(Error::other("injected"))
        } else {
            rename(from, to)
        }
    })
    .unwrap_err()
    .to_string();

    let aside = root.join(".rullst-restore-abc.old-wal");
    assert!(error.contains("could not be renamed back"), "{error}");
    assert!(error.contains(&aside.display().to_string()), "{error}");
    assert_eq!(std::fs::read(&aside).unwrap(), b"old wal frames");
    assert_eq!(std::fs::read(&target).unwrap(), b"old database");
    assert_eq!(std::fs::read(sidecar(&target, "-shm")).unwrap(), b"old shm");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn database_headers_are_classified() {
    let header = |write: u8, read: u8| {
        let mut bytes = SQLITE_MAGIC.to_vec();
        bytes.extend_from_slice(&[0x10, 0x00, write, read]);
        bytes
    };
    assert_eq!(mode_of_header(&[]), FileMode::Rollback);
    assert_eq!(mode_of_header(&header(2, 2)), FileMode::Wal);
    assert_eq!(mode_of_header(&header(1, 1)), FileMode::Rollback);
    assert_eq!(mode_of_header(&header(1, 2)), FileMode::Rollback);
    assert_eq!(mode_of_header(&header(2, 1)), FileMode::Rollback);
    assert_eq!(mode_of_header(&header(3, 2)), FileMode::NotDatabase);
    assert_eq!(mode_of_header(&header(2, 0)), FileMode::NotDatabase);
    assert_eq!(mode_of_header(&header(2, 2)[..19]), FileMode::NotDatabase);
    let mut other = header(2, 2);
    other[0] = b'X';
    assert_eq!(mode_of_header(&other), FileMode::NotDatabase);
    assert_eq!(
        mode_of_header(b"SQLite format 3\0overwritten"),
        FileMode::NotDatabase
    );
}
