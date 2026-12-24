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

    fn create_dir(&self, path: &Path) -> std::io::Result<()> {
        self.run("mkdir", Path::new(""), path, || RealFs.create_dir(path))
    }

    fn remove_dir(&self, path: &Path) -> std::io::Result<()> {
        self.run("rmdir", Path::new(""), path, || RealFs.remove_dir(path))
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
    assert_eq!(
        fs.log(),
        vec![
            "mkdir  app.db",
            "rename app.db-wal .rullst-restore-abc.old-wal",
            "rename app.db-shm .rullst-restore-abc.old-shm",
            "rename app.db-journal .rullst-restore-abc.old-journal",
            "sync",
            "rmdir  app.db",
            "link .rullst-restore-abc.tmp app.db",
            "sync",
        ]
    );
    let _ = std::fs::remove_dir_all(root);
}

/// What an application that started during the download has at the target.
fn application_starts(target: &Path) {
    std::fs::write(target, b"written by the application").unwrap();
    std::fs::write(sidecar(target, "-wal"), b"its own frames").unwrap();
}

fn assert_application_untouched(target: &Path) {
    assert_eq!(
        std::fs::read(target).unwrap(),
        b"written by the application"
    );
    assert_eq!(
        std::fs::read(sidecar(target, "-wal")).unwrap(),
        b"its own frames"
    );
}

/// Its `-wal` is not a leftover: moving it, even for an instant, would let
/// another connection start a second one.
#[test]
fn a_database_created_during_the_download_keeps_its_wal_in_place() {
    let (root, target, staged) = setup_new("install-running");
    application_starts(&target);
    let fs = test_fs(no_failure);

    let result = install_with(&fs, &staged, &target, "abc", false);

    assert!(
        matches!(result, Err(SqliteBackupError::TargetExists(ref path)) if path == &target.to_string_lossy()),
        "{result:?}"
    );
    assert_application_untouched(&target);
    assert_eq!(fs.log(), vec!["mkdir  app.db"]);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_database_created_without_leftovers_beside_it_is_left_alone() {
    let (root, target, staged) = setup_new("install-appeared-clean");
    std::fs::remove_file(sidecar(&target, "-wal")).unwrap();
    let fs = test_fs(|op, _, _| {
        if op == "link" {
            application_starts(&target);
        }
        None
    });

    let result = install_with(&fs, &staged, &target, "abc", false);

    assert!(
        matches!(result, Err(SqliteBackupError::TargetExists(ref path)) if path == &target.to_string_lossy()),
        "{result:?}"
    );
    assert_application_untouched(&target);
    assert_eq!(fs.log(), vec!["link .rullst-restore-abc.tmp app.db"]);
    assert_eq!(std::fs::read(&staged).unwrap(), b"restored database");
    let _ = std::fs::remove_dir_all(root);
}

/// The leftovers of an earlier database would damage the new one, and
/// renaming them back would replace its `-wal`.
#[test]
fn leftovers_are_not_put_beside_a_database_that_appeared() {
    let (root, target, staged) = setup_new("install-appeared");
    let fs = test_fs(|op, _, _| {
        if op == "link" {
            application_starts(&target);
        }
        None
    });

    let error = install_with(&fs, &staged, &target, "abc", false).unwrap_err();

    assert_application_untouched(&target);
    let aside = root.join(".rullst-restore-abc.old-wal");
    assert_eq!(std::fs::read(&aside).unwrap(), b"old wal frames");
    assert!(matches!(error, SqliteBackupError::Io(_)), "{error:?}");
    let error = error.to_string();
    assert!(error.contains("a database appeared at"), "{error}");
    assert!(error.contains(&aside.display().to_string()), "{error}");
    let _ = std::fs::remove_dir_all(root);
}

/// While leftovers are renamed, nothing can create a database there.
#[test]
fn the_name_is_held_while_leftovers_are_renamed() {
    let (root, target, staged) = setup_new("install-held");
    let attempts = std::cell::Cell::new(0);
    let fs = test_fs(|op, _, _| {
        if op == "rename" || op == "sync" {
            let created = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .open(&target);
            assert_eq!(created.is_ok(), target.is_file());
            attempts.set(attempts.get() + usize::from(created.is_err()));
        }
        None
    });

    install_with(&fs, &staged, &target, "abc", false).unwrap();

    // Three renames and the first sync; the last sync follows the link.
    assert_eq!(attempts.get(), 4);
    assert_eq!(std::fs::read(&target).unwrap(), b"restored database");
    let _ = std::fs::remove_dir_all(root);
}

/// The leftovers and the staged file, and nothing at the target.
fn assert_nothing_restored(root: &Path, target: &Path, error: &str) {
    assert!(error.contains("nothing was restored"), "{error}");
    assert_eq!(
        std::fs::read(sidecar(target, "-wal")).unwrap(),
        b"old wal frames"
    );
    assert_eq!(names(root), vec![".rullst-restore-abc.tmp", "app.db-wal"]);
}

#[test]
fn a_failure_before_a_new_target_has_its_name_puts_the_leftovers_back() {
    for (label, failing) in [
        ("install-new-mkdir", "mkdir  app.db"),
        ("install-new-aside", "rename app.db-shm"),
        ("install-new-sync", "sync"),
    ] {
        let (root, target, staged) = setup_new(label);
        let fs = test_fs(|op, from, to| {
            let step = format!("{op} {} {}", name(from), name(to));
            step.trim()
                .starts_with(failing)
                .then(|| Error::other("injected"))
        });
        let error = install_with(&fs, &staged, &target, "abc", false)
            .unwrap_err()
            .to_string();
        assert!(error.contains("injected"), "{error}");
        if failing.starts_with("mkdir") {
            assert!(error.contains("reserve the database's name"), "{error}");
            assert_eq!(names(&root), vec![".rullst-restore-abc.tmp", "app.db-wal"]);
        } else {
            assert_nothing_restored(&root, &target, &error);
        }
        let _ = std::fs::remove_dir_all(root);
    }
}

#[test]
fn a_directory_that_cannot_be_removed_is_named() {
    let (root, target, staged) = setup_new("install-new-rmdir");
    let fs = test_fs(|op, _, _| (op == "rmdir").then(|| Error::other("injected")));
    let error = install_with(&fs, &staged, &target, "abc", false)
        .unwrap_err()
        .to_string();
    assert!(error.contains(&target.display().to_string()), "{error}");
    assert!(error.contains("nothing was restored"), "{error}");
    assert_eq!(
        std::fs::read(sidecar(&target, "-wal")).unwrap(),
        b"old wal frames"
    );
    assert!(target.is_dir());
    let _ = std::fs::remove_dir_all(root);
}

/// Neither linked nor renamed into place, with and without an application
/// that starts right after.
#[test]
fn a_new_target_that_cannot_be_installed_leaves_no_leftover_beside_a_database() {
    for appears in [false, true] {
        let (root, target, staged) = setup_new("install-new-place");
        let fs = test_fs(|op, from, to| {
            let placing = op == "link" || (op == "rename" && name(from).ends_with(".tmp"));
            if appears && op == "rename" && name(from).ends_with(".tmp") {
                application_starts(&target);
            }
            (placing && name(to) == "app.db").then(|| Error::other("injected"))
        });
        let error = install_with(&fs, &staged, &target, "abc", false)
            .unwrap_err()
            .to_string();
        assert!(error.contains("injected"), "{error}");
        if appears {
            assert_application_untouched(&target);
            let aside = root.join(".rullst-restore-abc.old-wal");
            assert!(error.contains(&aside.display().to_string()), "{error}");
            assert_eq!(std::fs::read(&aside).unwrap(), b"old wal frames");
        } else {
            assert_nothing_restored(&root, &target, &error);
        }
        let _ = std::fs::remove_dir_all(root);
    }
}

#[test]
fn a_failed_install_without_leftovers_changes_nothing() {
    let (root, target, staged) = setup_new("install-new-clean");
    std::fs::remove_file(sidecar(&target, "-wal")).unwrap();
    let fs = test_fs(|op, _, _| (op != "sync").then(|| Error::other("injected")));
    let error = install_with(&fs, &staged, &target, "abc", false)
        .unwrap_err()
        .to_string();
    assert!(error.contains("nothing was restored"), "{error}");
    assert_eq!(names(&root), vec![".rullst-restore-abc.tmp"]);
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
    std::fs::remove_file(sidecar(&target, "-wal")).unwrap();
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
