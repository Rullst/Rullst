//! A server and an Artisan command whose standard output is closed, as when
//! the program it was piped to has exited, still work, and so do the lines
//! written to a standard error that fails. `println!` and `eprintln!` would
//! panic there.
#![cfg(unix)]

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, ExitStatus, Stdio};

const MARKER: &str = "RULLST_TEST_CLOSED_STDOUT_MARKER";

/// This test binary, running one of its tests as a process of its own.
fn process(test: &str, arguments: &[&str]) -> Command {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args(arguments)
        .args([test, "--exact", "--nocapture", "--test-threads=1"])
        .env(MARKER, "1")
        .env("RULLST_ENV", "development")
        .env_remove("DATABASE_URL")
        .env_remove("HOST")
        .env_remove("RULLST_HOST")
        .env_remove("PORT");
    command
}

/// Runs `command` and closes its standard output before its standard input.
fn run_with_closed_stdout(mut command: Command) -> ExitStatus {
    let mut child = command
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
    child.wait().unwrap()
}

/// Waits until [`run_with_closed_stdout`] has closed the standard output.
fn wait_for_closed_stdout() {
    std::io::stdin().lines().for_each(drop);
    let broken = writeln!(std::io::stdout(), "probe").and_then(|()| std::io::stdout().flush());
    assert!(broken.is_err(), "stdout is still open");
}

/// Runs `command` with a standard error where every write fails.
#[cfg(target_os = "linux")]
fn run_with_failing_stderr(mut command: Command) -> std::process::Output {
    let full = std::fs::OpenOptions::new()
        .write(true)
        .open("/dev/full")
        .unwrap();
    command.stderr(full).output().unwrap()
}

/// The process of the test below; does nothing in a normal run.
#[test]
fn server_process() {
    let Some(marker) = std::env::var_os(MARKER) else {
        return;
    };
    wait_for_closed_stdout();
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
    let mut command = process("server_process", &[]);
    command.current_dir(directory.path()).env(MARKER, &marker);
    run_with_closed_stdout(command);
    let result = std::fs::read_to_string(&marker).expect("the server panicked");
    assert_eq!(result, "Ok(())");
}

/// The process of the test below; does nothing in a normal run.
#[test]
fn edge_process() {
    if std::env::var_os(MARKER).is_none() {
        return;
    }
    wait_for_closed_stdout();
    let handler = |_| async { rullst_core::edge::EdgeResponse::new(200) };
    let emulator = rullst_core::edge::EdgeServer::new(handler).with_port(0);
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let serving = runtime.block_on(async {
        tokio::time::timeout(std::time::Duration::from_millis(200), emulator.run()).await
    });
    // The harness could not print a passed test.
    std::process::exit(if serving.is_err() { 0 } else { 1 });
}

#[test]
#[cfg_attr(miri, ignore)]
fn the_edge_emulator_serves_when_its_stdout_is_closed() {
    let status = run_with_closed_stdout(process("edge_process", &[]));
    assert_eq!(status.code(), Some(0));
}

/// The process of the tests below: the harness ignores the name of the Artisan
/// command, which matches no test. Does nothing in a normal run.
#[cfg(any(feature = "drivers-all", feature = "strict-sqlite"))]
#[test]
fn artisan_process() {
    let Some(kind) = std::env::var_os(MARKER) else {
        return;
    };
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        if kind == "stdout" {
            wait_for_closed_stdout();
        }
        let _ = rullst_core::artisan::check_and_run_artisan(Vec::new(), Vec::new()).await;
    });
    panic!("the command did not exit the process");
}

#[cfg(any(feature = "drivers-all", feature = "strict-sqlite"))]
#[test]
#[cfg_attr(miri, ignore)]
fn a_backup_succeeds_when_its_stdout_is_closed() {
    let directory = tempfile::tempdir().unwrap();
    let options = sqlx::sqlite::SqliteConnectOptions::new()
        .filename(directory.path().join("app.db"))
        .create_if_missing(true);
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        use sqlx::Connection;
        let mut database = sqlx::SqliteConnection::connect_with(&options)
            .await
            .unwrap();
        let table = sqlx::query("CREATE TABLE notes (id INTEGER PRIMARY KEY)");
        table.execute(&mut database).await.unwrap();
        database.close().await.unwrap();
    });
    let mut command = process("artisan_process", &["db:backup"]);
    command
        .current_dir(directory.path())
        .env(MARKER, "stdout")
        .env("DATABASE_URL", "sqlite:app.db");
    assert_eq!(run_with_closed_stdout(command).code(), Some(0));
    assert!(directory.path().join("storage/backups").exists());
}

#[cfg(all(
    target_os = "linux",
    any(feature = "drivers-all", feature = "strict-sqlite")
))]
#[test]
#[cfg_attr(miri, ignore)]
fn a_failed_command_exits_with_status_1_when_its_stderr_fails() {
    let directory = tempfile::tempdir().unwrap();
    let mut command = process("artisan_process", &["db:backup"]);
    command.current_dir(directory.path());
    assert_eq!(run_with_failing_stderr(command).status.code(), Some(1));
}

/// The process of the test below; does nothing in a normal run.
#[test]
fn stderr_process() {
    use tracing_subscriber::layer::SubscriberExt;
    let Some(directory) = std::env::var_os(MARKER) else {
        return;
    };
    assert!(writeln!(std::io::stderr(), "probe").is_err());
    let auditor = rullst_core::telemetry::RedactPersonalDataLayer;
    let subscriber = tracing_subscriber::registry().with(auditor);
    tracing::subscriber::with_default(subscriber, || tracing::info!(password = "x", "signed in"));
    let options = rullst_core::testing::SnapshotOptions::new();
    let directory = directory.to_str().unwrap();
    rullst_core::testing::__assert_html_snapshot(directory, "page", "<p>1</p>", options);
}

/// The telemetry auditor and the update of an HTML snapshot.
#[test]
#[cfg(target_os = "linux")]
#[cfg_attr(miri, ignore)]
fn library_lines_survive_a_failing_stderr() {
    let directory = tempfile::tempdir().unwrap();
    let mut command = process("stderr_process", &[]);
    command
        .env(MARKER, directory.path())
        .env("RULLST_UPDATE_SNAPSHOTS", "1");
    let output = run_with_failing_stderr(command);
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && text.contains("1 passed"),
        "{text}"
    );
    let snapshot = directory.path().join("tests/snapshots/page.html");
    assert!(snapshot.exists());
}
