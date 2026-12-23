//! An audit line that standard output refuses, as when the program that read it
//! has exited, is an error of `record_event`, and the event does not use up its
//! sequence number. `println!` would panic there.
#![cfg(unix)]

use rullst_security::{AuditChain, SecurityError, StdoutAuditLogger};
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::Arc;

const RESULT: &str = "RULLST_TEST_CLOSED_STDOUT_RESULT";
const SECRET: &[u8] = b"audit-key-material-with-32-plus-bytes";

/// The process of the test below; does nothing in a normal run.
#[test]
fn audit_process() {
    let Some(file) = std::env::var_os(RESULT) else {
        return;
    };
    let chain = AuditChain::try_new(SECRET, Arc::new(StdoutAuditLogger)).unwrap();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let record = || runtime.block_on(chain.record_event("actor", "create", "course:1", "{}"));
    assert_eq!(record().unwrap().sequence_id, 1);
    // The parent closes our stdout before it closes our stdin.
    std::io::stdin().lines().for_each(drop);
    let results: Vec<_> = (0..2).map(|_| record()).collect();
    std::fs::write(file, format!("{results:?}")).unwrap();
}

#[test]
#[cfg_attr(miri, ignore)]
fn a_lost_audit_line_is_an_error() {
    let file = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("audit-closed-stdout-{}", std::process::id()));
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "audit_process",
            "--exact",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(RESULT, &file)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    while !line.contains("[AUDIT LOG #1] ") {
        line.clear();
        assert_ne!(stdout.read_line(&mut line).unwrap(), 0, "no audit line");
    }
    let start = "[AUDIT LOG #1] actor=\"actor\" action=\"create\" resource=\"course:1\" hash=";
    assert!(line.contains(start) && line.ends_with('\n'), "{line}");
    drop(stdout);
    drop(child.stdin.take());
    child.wait().unwrap();
    let results = std::fs::read_to_string(&file).expect("the logger panicked");
    std::fs::remove_file(&file).unwrap();
    let error = SecurityError::AuditChainError(
        "the audit line was not written to standard output: Broken pipe (os error 32)".to_string(),
    );
    assert_eq!(results, format!("[Err({error:?}), Err({error:?})]"));
}
