#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::*;
use std::path::{Path, PathBuf};

const SOURCE: &str = "fn main(){}\n";

/// A program path that does not exist, so starting it fails on every OS.
fn missing(dir: &Path) -> PathBuf {
    dir.join("no-such-rustfmt")
}

#[test]
fn a_missing_rustfmt_is_named_with_how_to_install_it() {
    let dir = tempfile::tempdir().unwrap();
    let error = formatted_with(missing(dir.path()).as_os_str(), SOURCE, TIMEOUT).unwrap_err();
    assert!(matches!(error, FormatError::Missing(_)), "{error:?}");
    assert!(error.is_unavailable());
    let message = error.to_string();
    assert!(
        message.starts_with("rustfmt could not be started ("),
        "{message}"
    );
    assert!(
        message.ends_with(
            "install it with `rustup component add rustfmt`, which formats the generated Rust"
        ),
        "{message}"
    );
}

#[test]
fn the_messages_name_rustfmt_and_the_limit() {
    assert_eq!(
        FormatError::TimedOut(Duration::from_secs(10)).to_string(),
        "rustfmt did not finish within 10 seconds and was stopped"
    );
    assert_eq!(
        FormatError::Failed("it exited with 1".to_owned()).to_string(),
        "rustfmt could not format the generated Rust: it exited with 1"
    );
    assert!(FormatError::TimedOut(TIMEOUT).is_unavailable());
    assert!(!FormatError::Failed(String::new()).is_unavailable());
    assert_eq!(TIMEOUT, Duration::from_secs(10));
}

#[test]
fn a_batch_without_rustfmt_tries_once_and_keeps_every_source() {
    let dir = tempfile::tempdir().unwrap();
    let mut batch = Batch::with_program(missing(dir.path()).as_os_str(), TIMEOUT);
    assert!(batch.problem().is_none());
    assert_eq!(batch.format("fn a(){}".to_owned()), "fn a(){}");
    assert_eq!(batch.format("fn b(){}".to_owned()), "fn b(){}");
    assert!(matches!(batch.problem(), Some(FormatError::Missing(_))));
}

/// Stub `rustfmt` programs: shell scripts that record each start in `starts`.
#[cfg(unix)]
mod stubs {
    use super::*;
    use std::fs;
    use std::time::Instant;

    struct Stub {
        _dir: tempfile::TempDir,
        program: PathBuf,
        starts: PathBuf,
    }

    impl Stub {
        fn new(body: &str) -> Self {
            let dir = tempfile::tempdir().unwrap();
            let program = dir.path().join("rustfmt");
            let starts = dir.path().join("starts");
            let script = dir.path().join("script");
            let text = format!("#!/bin/sh\necho start >> '{}'\n{body}\n", starts.display());
            fs::write(&script, text).unwrap();
            // Another process copies the script into place: a program this
            // multi-threaded test process held open for writing could be
            // inherited by a concurrent fork and fail with ETXTBSY.
            let copied = std::process::Command::new("sh")
                .args(["-c", "cp \"$0\" \"$1\" && chmod 755 \"$1\""])
                .arg(&script)
                .arg(&program)
                .status()
                .unwrap();
            assert!(copied.success());
            Self {
                _dir: dir,
                program,
                starts,
            }
        }

        fn starts(&self) -> usize {
            fs::read_to_string(&self.starts)
                .map(|text| text.lines().count())
                .unwrap_or(0)
        }
    }

    const SHORT: Duration = Duration::from_millis(300);

    #[test]
    fn a_rustfmt_that_prints_its_input_is_read_back() {
        let stub = Stub::new("exec cat");
        let text = formatted_with(stub.program.as_os_str(), SOURCE, TIMEOUT).unwrap();
        assert_eq!(text, SOURCE);
        assert_eq!(stub.starts(), 1);
    }

    #[test]
    fn a_rustfmt_that_hangs_is_stopped_at_the_limit() {
        // Without `exec`, the shell's child `sleep` keeps the output pipe
        // open after the shell is killed: the result must not wait for it.
        for body in ["exec sleep 30", "sleep 30"] {
            let stub = Stub::new(body);
            let started = Instant::now();
            let error = formatted_with(stub.program.as_os_str(), SOURCE, SHORT).unwrap_err();
            assert!(
                started.elapsed() < Duration::from_secs(5),
                "{body}: waited {:?}",
                started.elapsed()
            );
            assert!(
                matches!(error, FormatError::TimedOut(limit) if limit == SHORT),
                "{error:?}"
            );
        }
    }

    #[test]
    fn a_rustfmt_that_refuses_the_source_fails_with_its_status() {
        let stub = Stub::new("cat > /dev/null\nexit 3");
        let error = formatted_with(stub.program.as_os_str(), SOURCE, TIMEOUT).unwrap_err();
        assert!(
            matches!(&error, FormatError::Failed(reason) if reason.contains('3')),
            "{error:?}"
        );
        assert!(!error.is_unavailable());
    }

    #[test]
    fn a_rustfmt_that_succeeds_while_a_child_holds_its_output_is_stopped() {
        // The shell exits 0 at once, but its background `sleep` keeps the
        // output pipe open: the read must end at the deadline.
        let stub = Stub::new("sleep 30 &\nexit 0");
        let started = Instant::now();
        let error = formatted_with(stub.program.as_os_str(), SOURCE, SHORT).unwrap_err();
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "waited {:?}",
            started.elapsed()
        );
        assert!(matches!(error, FormatError::TimedOut(_)), "{error:?}");
    }

    #[test]
    fn a_rustfmt_that_exits_without_reading_still_reports_its_failure() {
        let stub = Stub::new("exit 1");
        let source = "fn main(){}\n".repeat(100_000);
        let error = formatted_with(stub.program.as_os_str(), &source, TIMEOUT).unwrap_err();
        assert!(matches!(error, FormatError::Failed(_)), "{error:?}");
    }

    #[test]
    fn a_batch_stops_starting_a_rustfmt_that_hung_once() {
        let stub = Stub::new("exec sleep 30");
        let mut batch = Batch::with_program(stub.program.as_os_str(), SHORT);
        for source in ["fn a(){}", "fn b(){}", "fn c(){}"] {
            assert_eq!(batch.format(source.to_owned()), source);
        }
        assert_eq!(stub.starts(), 1);
        assert!(matches!(batch.problem(), Some(FormatError::TimedOut(_))));
    }

    #[test]
    fn a_batch_keeps_formatting_after_one_refused_source() {
        let stub = Stub::new("cat > /dev/null\nexit 1");
        let mut batch = Batch::with_program(stub.program.as_os_str(), TIMEOUT);
        for source in ["fn a(){}", "fn b(){}"] {
            assert_eq!(batch.format(source.to_owned()), source);
        }
        assert_eq!(stub.starts(), 2);
        assert!(matches!(batch.problem(), Some(FormatError::Failed(_))));
    }

    #[test]
    fn a_batch_keeps_the_first_problem_and_the_formatted_text() {
        let stub = Stub::new("tr a-z A-Z");
        let mut batch = Batch::with_program(stub.program.as_os_str(), TIMEOUT);
        assert_eq!(batch.format("fn a(){}".to_owned()), "FN A(){}");
        assert!(batch.problem().is_none());
    }
}
