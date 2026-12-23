//! A server whose standard output is closed, as when the program it was piped
//! to has exited, still starts, and the telemetry auditor reports on a standard
//! error that fails. `println!` and `eprintln!` would panic there.
#![cfg(unix)]

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

const MARKER: &str = "RULLST_TEST_CLOSED_STDOUT_MARKER";

/// The process of the test below; does nothing in a normal run.
#[test]
fn server_process() {
    let Some(marker) = std::env::var_os(MARKER) else {
        return;
    };
    // The parent closes our stdout before it closes our stdin.
    std::io::stdin().lines().for_each(drop);
    let broken = writeln!(std::io::stdout(), "probe").and_then(|()| std::io::stdout().flush());
    assert!(broken.is_err(), "stdout is still open");
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let router = rullst_core::Router::new();
    let result =
        runtime.block_on(rullst_core::server::Server::new(router).run_with_shutdown(0, async {}));
    std::fs::write(marker, format!("{result:?}")).unwrap();
}

#[test]
#[cfg_attr(miri, ignore)]
fn a_server_starts_when_its_stdout_is_closed() {
    let directory = tempfile::tempdir().unwrap();
    let marker = directory.path().join("marker");
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "server_process",
            "--exact",
            "--nocapture",
            "--test-threads=1",
        ])
        .current_dir(directory.path())
        .env(MARKER, &marker)
        .env("RULLST_ENV", "development")
        .env_remove("HOST")
        .env_remove("PORT")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    // The test harness prints before the test starts and would stop on a
    // closed stdout, so close it after that.
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    while !line.contains("running 1 test") {
        line.clear();
        assert_ne!(stdout.read_line(&mut line).unwrap(), 0, "no test ran");
    }
    // The harness writes "test server_process ... " before it runs the test.
    std::thread::sleep(std::time::Duration::from_millis(500));
    drop(stdout);
    drop(child.stdin.take());
    child.wait().unwrap();
    let result = std::fs::read_to_string(&marker).expect("the server panicked");
    assert_eq!(result, "Ok(())");
}

/// The process of the test below; does nothing in a normal run.
#[test]
fn auditor_process() {
    use tracing_subscriber::layer::SubscriberExt;
    if std::env::var_os(MARKER).is_none() {
        return;
    }
    assert!(writeln!(std::io::stderr(), "probe").is_err());
    let auditor = rullst_core::telemetry::RedactPersonalDataLayer;
    let subscriber = tracing_subscriber::registry().with(auditor);
    tracing::subscriber::with_default(subscriber, || tracing::info!(password = "x", "signed in"));
}

/// Every write to `/dev/full` fails.
#[test]
#[cfg(target_os = "linux")]
#[cfg_attr(miri, ignore)]
fn the_telemetry_auditor_survives_a_failing_stderr() {
    let full = std::fs::OpenOptions::new()
        .write(true)
        .open("/dev/full")
        .unwrap();
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["auditor_process", "--exact", "--nocapture"])
        .env(MARKER, "1")
        .stderr(full)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && text.contains("1 passed"),
        "{text}"
    );
}
