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

    /// Whether process `id` is running (a zombie is not).
    fn running(id: &str) -> bool {
        let output = std::process::Command::new("ps")
            .args(["-o", "stat=", "-p", id])
            .output()
            .unwrap();
        let state = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        !state.is_empty() && !state.starts_with('Z')
    }

    /// Both ways to reach the limit: the program is still running, or it has
    /// exited while a process it started holds the output pipe.
    #[test]
    fn a_stopped_rustfmt_leaves_no_process_it_started() {
        for body in [
            "sleep 60 &\necho $! > '@'\nwait",
            "sleep 60 &\necho $! > '@'\nexit 0",
            "(sleep 60 & echo $! > '@'; wait) &\nwait",
        ] {
            let dir = tempfile::tempdir().unwrap();
            let child = dir.path().join("child");
            let stub = Stub::new(&body.replace('@', &child.display().to_string()));
            // Long enough for the shell to record its child on a busy machine.
            let limit = Duration::from_secs(3);
            let error = formatted_with(stub.program.as_os_str(), SOURCE, limit).unwrap_err();
            assert!(matches!(error, FormatError::TimedOut(_)), "{error:?}");
            let id = fs::read_to_string(&child).unwrap().trim().to_owned();
            assert!(!id.is_empty(), "{body}");
            let waited = Instant::now();
            while running(&id) {
                assert!(
                    waited.elapsed() < Duration::from_secs(5),
                    "{body}: {id} still runs"
                );
                std::thread::sleep(Duration::from_millis(20));
            }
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

    const HUNG: &str = "RULLST_TEST_HUNG_RUSTFMT";

    /// The generator of the test below; does nothing in a normal run.
    #[test]
    fn interrupted_generator() {
        if let Some(program) = std::env::var_os(HUNG) {
            let _ = formatted_with(&program, SOURCE, Duration::from_secs(60));
        }
    }

    #[test]
    fn an_interrupted_generator_leaves_no_rustfmt_behind() {
        for signal in ["-INT", "-KILL"] {
            let dir = tempfile::tempdir().unwrap();
            let child = dir.path().join("child");
            let stub = Stub::new(&format!(
                "sleep 60 &\necho $! > '{}'\nwait",
                child.display()
            ));
            let (_, module) = module_path!().split_once("::").unwrap();
            let mut command = Command::new(std::env::current_exe().unwrap());
            command
                .args([&format!("{module}::interrupted_generator"), "--exact"])
                .env(HUNG, &stub.program)
                .stdout(Stdio::null());
            // The terminal signals the generator's whole group.
            configure_group(&mut command);
            let mut generator = command.spawn().unwrap();
            let started = Instant::now();
            let id = loop {
                match fs::read_to_string(&child) {
                    Ok(id) if id.ends_with('\n') => break id.trim().to_owned(),
                    _ => assert!(started.elapsed() < Duration::from_secs(30), "never ran"),
                }
                thread::sleep(POLL);
            };
            // At once: rustfmt never runs without its watchdog.
            assert!(running(&id));
            let sent = Command::new("kill")
                .args([signal, "--", &format!("-{}", generator.id())])
                .status()
                .unwrap();
            assert!(sent.success());
            assert!(!generator.wait().unwrap().success());
            let waited = Instant::now();
            while running(&id) {
                assert!(
                    waited.elapsed() < Duration::from_secs(5),
                    "{signal}: {id} still runs"
                );
                thread::sleep(POLL);
            }
        }
    }

    /// As on a system where an exit cannot be observed without reaping.
    #[test]
    fn a_reaped_rustfmt_keeps_its_status_and_gives_its_group_up() {
        let mut run = Run::start(Command::new("sleep").arg("60")).unwrap();
        assert!(!run.reap_if_exited().unwrap());
        assert!(run.group.is_armed());
        run.child.kill().unwrap();
        let started = Instant::now();
        while !run.reap_if_exited().unwrap() {
            assert!(started.elapsed() < Duration::from_secs(5));
            thread::sleep(POLL);
        }
        assert!(!run.group.is_armed());
        assert!(run.watchdog.is_none());
        assert!(!run.reap().unwrap().success());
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
    fn a_rustfmt_that_hung_is_not_waited_for_again() {
        let stub = Stub::new("exec sleep 30");
        assert!(formatted_with(stub.program.as_os_str(), SOURCE, SHORT).is_err());
        let mut batch = Batch::with_program(stub.program.as_os_str(), TIMEOUT);
        assert_eq!(batch.format(SOURCE.to_owned()), SOURCE);
        assert!(matches!(batch.problem(), Some(FormatError::TimedOut(_))));
        assert_eq!(stub.starts(), 1);
    }

    #[test]
    fn a_rustfmt_that_prints_nothing_does_not_empty_a_source() {
        for body in ["cat > /dev/null", "cat > /dev/null; echo"] {
            let stub = Stub::new(body);
            let mut batch = Batch::with_program(stub.program.as_os_str(), TIMEOUT);
            assert_eq!(batch.format(SOURCE.to_owned()), SOURCE);
            assert!(
                matches!(batch.problem(), Some(FormatError::Failed(reason)) if reason == "it printed nothing")
            );
            // Nothing in, nothing out is not a failure.
            assert!(formatted_with(stub.program.as_os_str(), "\n", TIMEOUT).is_ok());
        }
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

/// A batch file as `rustfmt`, waiting on a program that it started.
#[cfg(windows)]
#[test]
fn a_stopped_rustfmt_leaves_no_process_it_started_on_windows() {
    let dir = tempfile::tempdir().unwrap();
    // A name of its own, so the task list names this process only.
    let image = format!("rullst-child-{}.exe", std::process::id());
    let child = dir.path().join(&image);
    let system = std::env::var_os("SystemRoot").unwrap();
    std::fs::copy(Path::new(&system).join("System32").join("ping.exe"), &child).unwrap();
    let program = dir.path().join("rustfmt.bat");
    std::fs::write(
        &program,
        format!(
            "@echo off\r\n\"{}\" -n 60 127.0.0.1 > nul\r\n",
            child.display()
        ),
    )
    .unwrap();
    let running = || {
        let output = std::process::Command::new("tasklist")
            .args(["/NH", "/FI", &format!("IMAGENAME eq {image}")])
            .output()
            .unwrap();
        String::from_utf8_lossy(&output.stdout).contains("rullst-child")
    };
    let run = {
        let program = program.clone();
        std::thread::spawn(move || {
            formatted_with(program.as_os_str(), SOURCE, Duration::from_secs(5))
        })
    };
    let started = Instant::now();
    while !running() {
        assert!(
            started.elapsed() < Duration::from_secs(4),
            "the child never ran"
        );
        thread::sleep(Duration::from_millis(50));
    }
    let error = run.join().unwrap().unwrap_err();
    assert!(matches!(error, FormatError::TimedOut(_)), "{error:?}");
    let stopped = Instant::now();
    while running() {
        assert!(
            stopped.elapsed() < Duration::from_secs(5),
            "{image} still runs"
        );
        thread::sleep(Duration::from_millis(50));
    }
}
