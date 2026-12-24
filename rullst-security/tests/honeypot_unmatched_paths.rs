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
const TRAP: &str = "RULLST_TEST_HONEYPOT_PATH";
const WARNING: &str = "HoneypotLayer does not see its trap path";

/// The first line of the answer to `GET <path>`.
async fn probe(port: u16, path: &str) -> String {
    let mut stream = loop {
        match tokio::net::TcpStream::connect(("127.0.0.1", port)).await {
            Ok(stream) => break stream,
            Err(_) => tokio::time::sleep(Duration::from_millis(20)).await,
        }
    };
    let request = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.unwrap();
    answer.lines().next().unwrap_or_default().to_string()
}

/// The process of [`check`]; does nothing in a normal run.
#[tokio::test]
async fn scenario() {
    let Ok(scenario) = std::env::var(SCENARIO) else {
        return;
    };
    let mut app = axum::Router::new().route("/", axum::routing::get(|| async { "home" }));
    let page = || axum::routing::get(|| async { StatusCode::NOT_FOUND });
    let mut honeypot = HoneypotState::default();
    match scenario.as_str() {
        "own-fallback" => app = app.fallback(|| async { StatusCode::NOT_FOUND }),
        // rullst-access: public — test fixture: a page of a blog or CMS.
        "page-route" => app = app.route("/{slug}", page()),
        // rullst-access: public — test fixture: paths of two or more segments.
        "deep-route" => app = app.route("/{a}/{*rest}", page()),
        "trap-route" => {
            app = app.route("/old-admin", page());
            honeypot = HoneypotState::new(vec!["/old-admin".to_string()]);
        }
        "static-trap" => {
            app = app.fallback(|| async { StatusCode::NOT_FOUND });
            honeypot = HoneypotState::new(vec!["/static/.env".to_string()]);
        }
        "routed-static-trap" => {
            app = app.route("/static/.env", page());
            honeypot = HoneypotState::new(vec!["/static/.env".to_string()]);
        }
        // Nothing but a fallback, which Axum wraps later than a route.
        "only-fallback" => {
            app = axum::Router::new().fallback(|| async { StatusCode::NOT_FOUND });
            honeypot = HoneypotState::new(vec!["/static/.env".to_string()]);
        }
        _ => {}
    }
    if scenario != "no-honeypot" {
        app = app.layer(HoneypotLayer::new(honeypot));
    }
    let path = std::env::var(TRAP).unwrap();
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let client = async {
        let answer = tokio::time::timeout(Duration::from_secs(60), probe(port, &path))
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

/// Runs `scenario`, whose client asks for `path`, and checks the status of
/// the answer, its access-log line (none for a static file) and the trap
/// path that the start-up warning names, if there is one.
#[track_caller]
fn check(scenario: &str, with_static: bool, path: &str, status: u16, named: Option<&str>) {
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
        .env(TRAP, path)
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
    assert!(
        text.contains(&format!("ANSWER HTTP/1.1 {status}")),
        "{scenario}: {text}"
    );
    assert_eq!(
        text.matches(&format!("[HTTP] GET {path} -> {status}"))
            .count(),
        usize::from(!path.starts_with("/static/")),
        "{scenario}: {text}"
    );
    assert_eq!(
        text.matches(WARNING).count(),
        usize::from(named.is_some()),
        "{scenario}: {text}"
    );
    if let Some(named) = named {
        assert!(
            text.contains(&format!("{WARNING} {named}: ")),
            "{scenario}: {text}"
        );
    }
}

#[test]
fn a_honeypot_without_an_own_fallback_is_named_at_start_up() {
    check("honeypot", true, "/.env", 404, Some("/.env"));
}

#[test]
fn an_own_fallback_or_no_static_directory_lets_the_honeypot_work() {
    check("own-fallback", true, "/.env", 403, None);
    check("honeypot", false, "/.env", 403, None);
}

#[test]
fn an_application_without_a_honeypot_is_not_warned() {
    check("no-honeypot", true, "/.env", 404, None);
}

/// `/{slug}` takes the traps of one segment, so another one is named.
#[test]
fn a_route_that_matches_some_traps_leaves_the_others_named() {
    check("page-route", true, "/.env", 403, Some("/.git/config"));
    check(
        "page-route",
        true,
        "/.git/config",
        404,
        Some("/.git/config"),
    );
}

#[test]
fn a_trap_that_is_a_route_is_not_missed() {
    check("trap-route", true, "/old-admin", 403, None);
}

#[test]
fn a_wildcard_below_another_segment_does_not_hide_a_missed_trap() {
    check("deep-route", true, "/.env", 404, Some("/.env"));
}

#[test]
fn a_trap_below_static_is_named_even_with_an_own_fallback() {
    for scenario in ["static-trap", "only-fallback"] {
        check(scenario, true, "/static/.env", 404, Some("/static/.env"));
    }
}
