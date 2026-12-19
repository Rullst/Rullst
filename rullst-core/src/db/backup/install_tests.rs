//! Installing a restored file at the target, reading database headers and
//! parsing earlier backup records.

use super::SqliteBackupError;
use super::SqliteBackupRecord;
use super::install::{InstallFs, RealFs, install_with};
use super::journal::{FileMode, mode_of_header};
use super::snapshot::SQLITE_MAGIC;
use std::cell::RefCell;
use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};

/// The real filesystem, with a log of each operation and a hook that runs
/// before it: `Some(error)` makes the operation fail without running.
struct TestFs<F: Fn(&str, &Path, &Path) -> Option<Error>> {
    hook: F,
    log: RefCell<Vec<String>>,
}

fn test_fs<F: Fn(&str, &Path, &Path) -> Option<Error>>(hook: F) -> TestFs<F> {
    TestFs {
        hook,
        log: RefCell::new(Vec::new()),
    }
}

fn name(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}

impl<F: Fn(&str, &Path, &Path) -> Option<Error>> TestFs<F> {
    fn run(
        &self,
        op: &str,
        from: &Path,
        to: &Path,
        real: impl FnOnce() -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        self.log.borrow_mut().push(
            format!("{op} {} {}", name(from), name(to))
                .trim()
                .to_string(),
        );
        match (self.hook)(op, from, to) {
            Some(error) => Err(error),
            None => real(),
        }
    }

    fn log(&self) -> Vec<String> {
        self.log.borrow().clone()
    }
}

impl<F: Fn(&str, &Path, &Path) -> Option<Error>> InstallFs for TestFs<F> {
    fn rename(&self, from: &Path, to: &Path) -> std::io::Result<()> {
        self.run("rename", from, to, || RealFs.rename(from, to))
    }

    fn hard_link(&self, from: &Path, to: &Path) -> std::io::Result<()> {
        self.run("link", from, to, || RealFs.hard_link(from, to))
    }

    fn exists(&self, path: &Path) -> bool {
        RealFs.exists(path)
    }

    fn sync_dir(&self, dir: &Path) -> std::io::Result<()> {
        self.run("sync", Path::new(""), Path::new(""), || {
            RealFs.sync_dir(dir)
        })
    }
}

fn no_failure(_: &str, _: &Path, _: &Path) -> Option<Error> {
    None
}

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

fn assert_left_in_place(root: &Path, target: &Path) {
    assert_eq!(std::fs::read(target).unwrap(), b"old database");
    assert_eq!(
        std::fs::read(sidecar(target, "-wal")).unwrap(),
        b"old wal frames"
    );
    assert_eq!(std::fs::read(sidecar(target, "-shm")).unwrap(), b"old shm");
    assert_eq!(
        names(root),
        vec![
            ".rullst-restore-abc.tmp",
            "app.db",
            "app.db-shm",
            "app.db-wal"
        ]
    );
}

#[test]
fn the_directory_is_synced_after_setting_aside_and_after_the_rename() {
    let (root, target, staged) = setup("install-ok");
    let fs = test_fs(no_failure);

    install_with(&fs, &staged, &target, "abc", true).unwrap();

    assert_eq!(std::fs::read(&target).unwrap(), b"restored database");
    assert_eq!(names(&root), vec!["app.db".to_string()]);
    assert_eq!(
        fs.log(),
        vec![
            "rename app.db-wal .rullst-restore-abc.old-wal",
            "rename app.db-shm .rullst-restore-abc.old-shm",
            "rename app.db-journal .rullst-restore-abc.old-journal",
            "sync",
            "rename .rullst-restore-abc.tmp app.db",
            "sync",
        ]
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn without_sidecars_only_the_rename_is_synced() {
    let (root, target, staged) = setup("install-no-sidecars");
    std::fs::remove_file(sidecar(&target, "-wal")).unwrap();
    std::fs::remove_file(sidecar(&target, "-shm")).unwrap();
    let fs = test_fs(no_failure);

    install_with(&fs, &staged, &target, "abc", true).unwrap();

    assert_eq!(std::fs::read(&target).unwrap(), b"restored database");
    assert_eq!(
        fs.log().iter().filter(|op| *op == "sync").count(),
        1,
        "{:?}",
        fs.log()
    );
    assert_eq!(fs.log().last().map(String::as_str), Some("sync"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_failed_install_leaves_the_replaced_database_and_its_sidecars() {
    let (root, target, staged) = setup("install-fails");
    let fs = test_fs(|op, _, to| {
        (op == "rename" && name(to) == "app.db").then(|| Error::other("injected failure"))
    });

    let error = install_with(&fs, &staged, &target, "abc", true)
        .unwrap_err()
        .to_string();

    assert!(error.contains("injected failure"), "{error}");
    assert!(
        error.contains("previous database was left in place"),
        "{error}"
    );
    assert!(!error.contains("could not be renamed back"), "{error}");
    assert_left_in_place(&root, &target);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_failed_first_sync_puts_the_sidecars_back() {
    let (root, target, staged) = setup("install-sync-fails");
    let fs = test_fs(|op, _, _| (op == "sync").then(|| Error::other("injected sync")));

    let error = install_with(&fs, &staged, &target, "abc", true)
        .unwrap_err()
        .to_string();

    assert!(
        error.contains("sync the directory after setting aside"),
        "{error}"
    );
    assert!(
        error.contains("previous database was left in place"),
        "{error}"
    );
    assert_left_in_place(&root, &target);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_failed_second_sync_keeps_and_names_the_files_set_aside() {
    let (root, target, staged) = setup("install-sync2-fails");
    // Fails only the second sync.
    let syncs = std::cell::Cell::new(0);
    let fs = test_fs(|op, _, _| {
        if op != "sync" {
            return None;
        }
        syncs.set(syncs.get() + 1);
        (syncs.get() == 2).then(|| Error::other("injected sync"))
    });

    let error = install_with(&fs, &staged, &target, "abc", true)
        .unwrap_err()
        .to_string();

    let aside = root.join(".rullst-restore-abc.old-wal");
    assert!(error.contains("syncing its directory failed"), "{error}");
    assert!(error.contains(&aside.display().to_string()), "{error}");
    assert_eq!(std::fs::read(&target).unwrap(), b"restored database");
    assert_eq!(std::fs::read(&aside).unwrap(), b"old wal frames");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_sidecar_that_cannot_be_set_aside_puts_back_the_earlier_ones() {
    let (root, target, staged) = setup("install-aside-fails");
    let fs = test_fs(|op, from, _| {
        (op == "rename" && name(from) == "app.db-shm")
            .then(|| Error::new(ErrorKind::PermissionDenied, "injected"))
    });

    let error = install_with(&fs, &staged, &target, "abc", true)
        .unwrap_err()
        .to_string();

    assert!(error.contains("`-shm`"), "{error}");
    assert!(
        error.contains("previous database was left in place"),
        "{error}"
    );
    assert_left_in_place(&root, &target);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_sidecar_that_cannot_be_put_back_is_named_and_kept() {
    let (root, target, staged) = setup("install-back-fails");
    let fs = test_fs(|op, _, to| {
        (op == "rename" && matches!(name(to).as_str(), "app.db" | "app.db-wal"))
            .then(|| Error::other("injected"))
    });

    let error = install_with(&fs, &staged, &target, "abc", true)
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

/// A missing target with an orphan `-wal` beside it, and a staged file.
fn setup_new(label: &str) -> (PathBuf, PathBuf, PathBuf) {
    let (root, target, staged) = setup(label);
    std::fs::remove_file(&target).unwrap();
    std::fs::remove_file(sidecar(&target, "-shm")).unwrap();
    (root, target, staged)
}

#[test]
fn a_new_target_is_linked_and_an_orphan_wal_never_applies_to_it() {
    let (root, target, staged) = setup_new("install-new");
    let fs = test_fs(no_failure);

    install_with(&fs, &staged, &target, "abc", false).unwrap();

    assert_eq!(std::fs::read(&target).unwrap(), b"restored database");
    assert_eq!(names(&root), vec!["app.db".to_string()]);
    assert!(
        fs.log()
            .contains(&"link .rullst-restore-abc.tmp app.db".to_string())
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_database_created_during_the_restore_is_left_alone() {
    let (root, target, staged) = setup_new("install-appeared");
    // The application starts during the download and creates its database.
    let fs = test_fs(|op, _, to| {
        if op == "link" {
            std::fs::write(to, b"written by the application").unwrap();
        }
        None
    });

    let result = install_with(&fs, &staged, &target, "abc", false);

    assert!(
        matches!(result, Err(SqliteBackupError::TargetExists(ref path)) if path == &target.to_string_lossy()),
        "{result:?}"
    );
    assert_eq!(
        std::fs::read(&target).unwrap(),
        b"written by the application"
    );
    assert_eq!(
        std::fs::read(sidecar(&target, "-wal")).unwrap(),
        b"old wal frames"
    );
    assert_eq!(std::fs::read(&staged).unwrap(), b"restored database");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn without_hard_links_the_name_is_checked_before_the_rename() {
    let unsupported = || Some(Error::new(ErrorKind::Unsupported, "no hard links"));

    let (root, target, staged) = setup_new("install-no-links");
    let fs = test_fs(|op, _, _| if op == "link" { unsupported() } else { None });
    install_with(&fs, &staged, &target, "abc", false).unwrap();
    assert_eq!(std::fs::read(&target).unwrap(), b"restored database");
    assert_eq!(names(&root), vec!["app.db".to_string()]);
    let _ = std::fs::remove_dir_all(root);

    let (root, target, staged) = setup_new("install-no-links-appeared");
    let fs = test_fs(|op, _, to| {
        if op != "link" {
            return None;
        }
        std::fs::write(to, b"written by the application").unwrap();
        unsupported()
    });
    let result = install_with(&fs, &staged, &target, "abc", false);
    assert!(
        matches!(result, Err(SqliteBackupError::TargetExists(_))),
        "{result:?}"
    );
    assert_eq!(
        std::fs::read(&target).unwrap(),
        b"written by the application"
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn an_appeared_database_with_a_sidecar_not_put_back_is_reported() {
    let (root, target, staged) = setup_new("install-appeared-back");
    let fs = test_fs(|op, _, to| {
        if op == "link" {
            std::fs::write(to, b"written by the application").unwrap();
        }
        (op == "rename" && name(to) == "app.db-wal").then(|| Error::other("injected"))
    });

    let error = install_with(&fs, &staged, &target, "abc", false).unwrap_err();

    let aside = root.join(".rullst-restore-abc.old-wal");
    assert!(matches!(error, SqliteBackupError::Io(_)), "{error:?}");
    let error = error.to_string();
    assert!(error.contains("appeared"), "{error}");
    assert!(error.contains(&aside.display().to_string()), "{error}");
    assert_eq!(std::fs::read(&aside).unwrap(), b"old wal frames");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn an_rc1_record_without_a_journal_mode_parses() {
    let record: SqliteBackupRecord = serde_json::from_str(
        r#"{"object_key":"backups/sqlite/20261201T030000Z-abcdef12.db","sha256":"00","size_bytes":4096,"created_at_utc":"2026-12-01T03:00:00.000Z"}"#,
    )
    .unwrap();
    assert_eq!(record.journal_mode, None);
    assert!(
        !serde_json::to_string(&record)
            .unwrap()
            .contains("journal_mode")
    );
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
