//! The log driver still logs a message when its standard output is closed, as
//! when the program it was piped to has exited. `println!` would panic there.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use rullst_mail::{LogDriver, MailDriver, Message};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

const CHILD: &str = "RULLST_TEST_CLOSED_STDOUT_CHILD";

/// The process of the test below; does nothing in a normal run.
#[test]
fn log_process() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    // The parent closes our stdout before it closes our stdin.
    std::io::stdin().lines().for_each(drop);
    assert!(writeln!(std::io::stdout(), "probe").is_err());
    let message = Message::new()
        .from("sender@example.com")
        .to("reader@example.com")
        .subject("Subject")
        .text("Body");
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(LogDriver.send(&message)).unwrap();
}

#[test]
#[cfg_attr(miri, ignore)]
fn a_message_is_logged_when_stdout_is_closed() {
    let log = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("closed-stdout-{}.log", std::process::id()));
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["log_process", "--exact", "--nocapture", "--test-threads=1"])
        .env(CHILD, "1")
        .env("MAIL_LOG_PATH", &log)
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
    // The harness writes "test log_process ... " before it runs the test.
    std::thread::sleep(std::time::Duration::from_millis(500));
    drop(stdout);
    drop(child.stdin.take());
    child.wait().unwrap();
    let logged = std::fs::read_to_string(&log).expect("the driver panicked");
    std::fs::remove_file(&log).unwrap();
    assert!(logged.starts_with("[MAIL LOGGED] "), "{logged}");
}
