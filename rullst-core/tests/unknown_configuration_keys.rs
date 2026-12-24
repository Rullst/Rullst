//! `Server` names the keys of `Rullst.toml` that it ignores when it starts.
//! The server runs in a process of its own, in a temporary directory.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use rullst_core::{Server, routes};
use std::process::Command;

const MARKER: &str = "RULLST_TEST_UNKNOWN_KEYS_SERVER";

/// The process of the test below; does nothing in a normal run.
#[tokio::test]
async fn server_process() {
    if std::env::var_os(MARKER).is_none() {
        return;
    }
    Server::new(routes![get("/" => || async { "ok" })])
        .run_with_shutdown(0, async {})
        .await
        .unwrap();
    println!("SERVED");
}

#[test]
#[cfg_attr(miri, ignore)]
fn a_server_starts_and_names_each_unknown_key_without_its_value() {
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(
        directory.path().join("Rullst.toml"),
        "[database]\nmax_connection = \"first-value\"\n\
         [security]\nwaf_enable = \"second-value\"\n\
         [server]\nport = \"third-value\"\n",
    )
    .unwrap();
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "server_process", "--nocapture"])
        .current_dir(directory.path())
        .env(MARKER, "1")
        .env_remove("RUST_LOG")
        .env_remove("RULLST_ENV")
        .env_remove("DATABASE_URL")
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.status.success(), "{text}");
    assert!(text.contains("SERVED"), "{text}");
    for key in [
        "`[database] max_connection`",
        "`[security] waf_enable`",
        "`[server] port`",
    ] {
        assert_eq!(text.matches(key).count(), 1, "{key}: {text}");
    }
    assert!(!text.contains("-value"), "{text}");
}
