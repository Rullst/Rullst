//! How both spools open their journal file on Unix.

use super::*;
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};

fn temporary_journal(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "rullst-security-siem-open-{label}-{}-{}.spool",
        std::process::id(),
        rand::random::<u64>()
    ))
}

fn mode_of(path: &Path) -> u32 {
    std::fs::metadata(path)
        .expect("journal metadata")
        .permissions()
        .mode()
        & 0o777
}

#[test]
fn a_new_unsigned_spool_is_owner_only() {
    let path = temporary_journal("mode");
    let spool = DurableSiemSpool::try_open(&path).expect("create spool");
    assert_eq!(mode_of(&path), 0o600);
    drop(spool);
    std::fs::remove_file(path).expect("remove journal");
}

#[test]
fn an_existing_journal_keeps_its_permissions() {
    let path = temporary_journal("existing");
    std::fs::write(&path, b"").expect("create journal");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640)).expect("set mode");
    let spool = DurableSiemSpool::try_open(&path).expect("open spool");
    assert_eq!(mode_of(&path), 0o640);
    drop(spool);
    std::fs::remove_file(path).expect("remove journal");
}

#[test]
fn the_open_does_not_follow_a_symbolic_link() {
    // Both spools refuse a link they can see before opening; this is the
    // open itself, for a link planted between that check and the open.
    let target = temporary_journal("target");
    let link = temporary_journal("link");
    std::fs::write(&target, b"").expect("create target");
    symlink(&target, &link).expect("create link");
    let error = open_journal_file(&link).expect_err("a link is not opened");
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    assert_eq!(error.raw_os_error(), Some(libc::ELOOP));
    drop(error);
    std::fs::remove_file(&link).expect("remove link");
    std::fs::remove_file(&target).expect("remove target");

    // A dangling link is not followed to create its target either.
    symlink(&target, &link).expect("create dangling link");
    assert!(open_journal_file(&link).is_err());
    assert!(!target.exists(), "the target of the link was created");
    std::fs::remove_file(&link).expect("remove link");
}

#[test]
fn the_journal_is_opened_for_reading_and_appending() {
    use std::io::{Read as _, Seek as _, SeekFrom, Write as _};

    let path = temporary_journal("append");
    std::fs::write(&path, b"first").expect("create journal");
    let mut file = open_journal_file(&path).expect("open journal");
    file.write_all(b"-second").expect("append");
    file.seek(SeekFrom::Start(0)).expect("rewind");
    let mut content = String::new();
    file.read_to_string(&mut content).expect("read");
    assert_eq!(content, "first-second");
    std::fs::remove_file(path).expect("remove journal");
}
