#![allow(clippy::unwrap_used)]

use super::*;
use std::ffi::OsStr;
use std::time::Duration;

const FORMATTED: &str = "fn main() {}\n";
const CROWDED: &str = "fn main(){}\n";

/// `before` and `written` as `src/file.rs`, after the pass.
fn passed(before: Option<&str>, written: &str, rustfmt: &mut Batch) -> String {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("src/file.rs");
    fs::create_dir(dir.path().join("src")).unwrap();
    if let Some(before) = before {
        fs::write(&path, before).unwrap();
    }
    let roots = [dir.path()];
    let snapshot = contents(&roots);
    assert_eq!(snapshot.len(), usize::from(before.is_some()));
    fs::write(&path, written).unwrap();
    format_changed(&roots, &snapshot, rustfmt);
    fs::read_to_string(&path).unwrap()
}

#[test]
fn new_and_empty_files_are_formatted() {
    for before in [None, Some(""), Some("\n")] {
        let mut rustfmt = Batch::new();
        assert_eq!(passed(before, CROWDED, &mut rustfmt), FORMATTED);
        assert!(rustfmt.problem().is_none());
    }
}

#[test]
fn a_changed_file_keeps_the_layout_the_application_gave_it() {
    let added = "fn a() {}\nfn b(){}\n";
    let mut rustfmt = Batch::new();
    assert_eq!(
        passed(Some("fn a() {}\n"), added, &mut rustfmt),
        "fn a() {}\nfn b() {}\n"
    );
    // Not formatted before, or not Rust that rustfmt reads: left alone, and
    // not a problem of the generated code.
    for before in ["fn a()   {}\n", "fn a( {\n"] {
        assert_eq!(passed(Some(before), added, &mut rustfmt), added);
    }
    assert!(rustfmt.problem().is_none());
}

#[test]
fn a_file_the_generator_did_not_change_is_left_alone() {
    let mut rustfmt = Batch::new();
    assert_eq!(passed(Some(CROWDED), CROWDED, &mut rustfmt), CROWDED);
    assert!(rustfmt.problem().is_none());
}

#[test]
fn a_missing_rustfmt_leaves_the_files_as_written_and_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    let program = dir.path().join("no-such-rustfmt");
    for before in [None, Some(FORMATTED)] {
        let mut rustfmt = Batch::with_program(OsStr::new(&program), Duration::from_secs(10));
        assert_eq!(passed(before, CROWDED, &mut rustfmt), CROWDED);
        assert!(rustfmt.problem().is_some());
        assert!(!rustfmt.is_formatted(FORMATTED));
    }
}

/// A Windows checkout: rustfmt accepts CRLF, and generators add LF lines.
#[test]
fn a_crlf_file_is_formatted_and_keeps_its_line_ending() {
    let mut rustfmt = Batch::new();
    let added = "fn a() {}\r\nfn b(){}\n";
    assert_eq!(
        passed(Some("fn a() {}\r\n"), added, &mut rustfmt),
        "fn a() {}\r\nfn b() {}\r\n"
    );
    // Its own layout is kept, and so is its ending.
    assert_eq!(
        passed(Some("fn a()  {}\r\n"), added, &mut rustfmt),
        "fn a() {}\r\nfn b(){}\r\n"
    );
    // Both endings already: rustfmt would change it, so it is left alone.
    let mixed = "fn a() {}\r\nfn c() {}\n";
    assert_eq!(passed(Some(mixed), added, &mut rustfmt), added);
    // A new file is written with LF, whatever rustfmt read.
    assert_eq!(passed(None, "fn a(){}\r\n", &mut rustfmt), "fn a() {}\n");
    assert!(rustfmt.problem().is_none());
}

/// `newline_style = "Windows"` makes rustfmt print CRLF for every file.
#[cfg(unix)]
#[test]
fn a_newline_style_does_not_make_a_formatted_file_look_unformatted() {
    let dir = tempfile::tempdir().unwrap();
    let program = dir.path().join("rustfmt-windows");
    let script = dir.path().join("script");
    fs::write(
        &script,
        "#!/bin/sh\nexec rustfmt --config newline_style=Windows \"$@\"\n",
    )
    .unwrap();
    // Copied by another process, as in rustfmt_tests.rs (ETXTBSY).
    let copied = std::process::Command::new("sh")
        .args(["-c", "cp \"$0\" \"$1\" && chmod 755 \"$1\""])
        .args([&script, &program])
        .status();
    assert!(copied.unwrap().success());
    let mut rustfmt = Batch::with_program(program.as_os_str(), Duration::from_secs(10));
    let formatted = "fn a() {}\r\nfn b() {}\r\n";
    let added = "fn a() {}\r\nfn b(){}\n";
    assert_eq!(
        passed(Some("fn a() {}\r\n"), added, &mut rustfmt),
        formatted
    );
    assert_eq!(passed(Some("\r\n"), added, &mut rustfmt), formatted);
    // A new file has the ending the project asks for.
    assert_eq!(passed(None, added, &mut rustfmt), formatted);
    assert_eq!(
        passed(Some("fn a() {}\n"), added, &mut rustfmt),
        "fn a() {}\nfn b() {}\n"
    );
    assert!(rustfmt.problem().is_none());
}
