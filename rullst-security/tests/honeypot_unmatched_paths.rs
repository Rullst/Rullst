//! `HoneypotLayer` under `rullst::Server` with a `static/` directory. Each
//! scenario is this test binary run again in a temporary directory, whose
//! real server answers one real connection and whose output is checked.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use axum::http::StatusCode;
use rullst_core::server::Server;
use rullst_security::{HoneypotLayer, HoneypotState};
use std::process::Command;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const SCENARIO: &str = "RULLST_TEST_HONEYPOT_SCENARIO";
const WARNING: &str = "HoneypotLayer does not see the paths that no route matches";

/// The first line of the answer to `GET /.env`.
async fn probe(port: u16) -> String {
    let mut stream = loop {
        match tokio::net::TcpStream::connect(("127.0.0.1", port)).await {
            Ok(stream) => break stream,
            Err(_) => tokio::time::sleep(Duration::from_millis(20)).await,
        }
    };
    stream
        .write_all(b"GET /.env HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
        .await
        .unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.unwrap();
    answer.lines().next().unwrap_or_default().to_string()
}

/// The process of the tests below; does nothing in a normal run.
#[tokio::test]
async fn scenario() {
    let Ok(scenario) = std::env::var(SCENARIO) else {
        return;
    };
    let mut app = axum::Router::new().route("/", axum::routing::get(|| async { "home" }));
    if scenario == "own-fallback" {
        app = app.fallback(|| async { StatusCode::NOT_FOUND });
    }
    if scenario != "no-honeypot" {
        app = app.layer(HoneypotLayer::new(HoneypotState::default()));
    }
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let client = async {
        let answer = tokio::time::timeout(Duration::from_secs(60), probe(port))
            .await
            .expect("the server answers");
        println!("ANSWER {answer}");
        stop.send(()).unwrap();
    };
    let server = Server::new(app.into()).run_with_shutdown(port, async {
        let _ = stopped.await;
    });
    let (served, ()) = tokio::join!(server, client);
    served.unwrap();
}

/// Everything `scenario` printed, with or without a `static/` directory.
fn run(scenario: &str, with_static: bool) -> String {
    let directory = std::env::temp_dir().join(format!(
        "rullst-security-honeypot-{scenario}-{with_static}-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&directory).unwrap();
    if with_static {
        std::fs::create_dir_all(directory.join("static")).unwrap();
    }
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "scenario", "--nocapture"])
        .current_dir(&directory)
        .env(SCENARIO, scenario)
        .env_remove("RUST_LOG")
        .env_remove("RULLST_ENV")
        .env_remove("RULLST_ACCESS_LOG")
        .output()
        .unwrap();
    std::fs::remove_dir_all(&directory).unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.status.success(), "{scenario}: {text}");
    text
}

#[test]
fn a_honeypot_without_an_own_fallback_is_named_at_start_up() {
    let text = run("honeypot", true);
    assert_eq!(text.matches(WARNING).count(), 1, "{text}");
    // The trap path is a plain 404, and the access log has its line.
    assert!(text.contains("ANSWER HTTP/1.1 404"), "{text}");
    assert_eq!(text.matches("[HTTP] GET /.env -> 404").count(), 1, "{text}");
}

#[test]
fn an_own_fallback_or_no_static_directory_lets_the_honeypot_work() {
    for (scenario, with_static) in [("own-fallback", true), ("honeypot", false)] {
        let text = run(scenario, with_static);
        assert!(!text.contains(WARNING), "{text}");
        assert!(text.contains("ANSWER HTTP/1.1 403"), "{text}");
        assert_eq!(text.matches("[HTTP] GET /.env -> 403").count(), 1, "{text}");
    }
}

#[test]
fn an_application_without_a_honeypot_is_not_warned() {
    let text = run("no-honeypot", true);
    assert!(!text.contains(WARNING), "{text}");
    assert!(text.contains("ANSWER HTTP/1.1 404"), "{text}");
    assert_eq!(text.matches("[HTTP] GET /.env -> 404").count(), 1, "{text}");
}
