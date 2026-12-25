//! The limits over real loopback connections: each test starts
//! [`serve`] on an ephemeral port and talks raw HTTP/1.1 to it.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use crate::config::{Environment, SecurityConfig};
use axum::body::Bytes;
use axum::response::IntoResponse;
use futures_util::StreamExt;
use std::net::SocketAddr;
use std::time::Instant;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

pub(super) const PATIENCE: Duration = Duration::from_secs(5);

pub(super) struct Running {
    pub(super) address: SocketAddr,
    stop: oneshot::Sender<()>,
    task: JoinHandle<std::io::Result<()>>,
}

impl Running {
    pub(super) async fn connect(&self) -> TcpStream {
        TcpStream::connect(self.address).await.unwrap()
    }

    /// Sends the shutdown signal and waits for `serve` to return.
    pub(super) async fn stop(self) -> Duration {
        let started = Instant::now();
        let _ = self.stop.send(());
        tokio::time::timeout(Duration::from_secs(30), self.task)
            .await
            .expect("serve returns")
            .unwrap()
            .unwrap();
        started.elapsed()
    }
}

pub(super) async fn start(app: axum::Router, limits: Limits) -> Running {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (stop, stopped) = oneshot::channel::<()>();
    let task = tokio::spawn(serve(listener, app, limits, async move {
        let _ = stopped.await;
    }));
    Running {
        address,
        stop,
        task,
    }
}

async fn length(body: Bytes) -> String {
    body.len().to_string()
}

pub(super) fn uploads(body_timeout: Option<Duration>) -> axum::Router {
    let app = axum::Router::new()
        .route("/upload", axum::routing::post(length))
        .route("/", axum::routing::get(|| async { "ok" }));
    match body_timeout {
        Some(timeout) => apply_body_deadline(app, timeout),
        None => app,
    }
}

fn upload_head(length: usize) -> String {
    format!(
        "POST /upload HTTP/1.1\r\nHost: localhost\r\nContent-Type: text/plain\r\nContent-Length: {length}\r\n\r\n"
    )
}

pub(super) const GET: &[u8] = b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n";

/// Everything the server sends until it closes the connection, and when
/// that happened.
pub(super) async fn read_until_closed(stream: &mut TcpStream) -> (String, Duration) {
    let started = Instant::now();
    let mut received = Vec::new();
    tokio::time::timeout(PATIENCE, stream.read_to_end(&mut received))
        .await
        .expect("the server closes the connection")
        .unwrap_or_default();
    (
        String::from_utf8_lossy(&received).into_owned(),
        started.elapsed(),
    )
}

/// One response on a keep-alive connection: its head and its
/// `Content-Length` body.
pub(super) async fn read_response(stream: &mut TcpStream) -> String {
    let mut received = Vec::new();
    let mut buffer = [0_u8; 1024];
    loop {
        let read = tokio::time::timeout(PATIENCE, stream.read(&mut buffer))
            .await
            .expect("a response")
            .unwrap();
        assert_ne!(read, 0, "closed before a whole response");
        received.extend_from_slice(&buffer[..read]);
        let text = String::from_utf8_lossy(&received).into_owned();
        if let Some(end) = text.find("\r\n\r\n") {
            let length = text[..end]
                .lines()
                .find_map(|line| {
                    let (name, value) = line.split_once(':')?;
                    name.eq_ignore_ascii_case("content-length")
                        .then(|| value.trim().parse::<usize>().ok())?
                })
                .unwrap_or(0);
            if received.len() >= end + 4 + length {
                return text;
            }
        }
    }
}

/// Whether the server sends anything on `stream` within half a second.
pub(super) async fn silent(stream: &mut TcpStream) -> bool {
    let mut buffer = [0_u8; 64];
    tokio::time::timeout(Duration::from_millis(500), stream.read(&mut buffer))
        .await
        .is_err()
}

pub(super) fn assert_near(elapsed: Duration, deadline: Duration) {
    assert!(
        elapsed + Duration::from_millis(50) >= deadline,
        "ended after {elapsed:?}, before the deadline of {deadline:?}"
    );
    assert!(
        elapsed < deadline + PATIENCE,
        "ended after {elapsed:?}, long after the deadline of {deadline:?}"
    );
}

#[tokio::test]
async fn a_stalled_half_body_is_answered_408_and_closed_at_the_deadline() {
    let deadline = Duration::from_millis(400);
    let running = start(
        uploads(Some(deadline)),
        Limits {
            body_timeout: Some(deadline),
            ..Limits::default()
        },
    )
    .await;
    let mut client = running.connect().await;
    client
        .write_all(upload_head(1000).as_bytes())
        .await
        .unwrap();
    client.write_all(&[b'a'; 500]).await.unwrap();
    let (response, elapsed) = read_until_closed(&mut client).await;
    assert!(response.starts_with("HTTP/1.1 408 "), "{response}");
    assert!(
        response.to_ascii_lowercase().contains("connection: close"),
        "{response}"
    );
    assert_near(elapsed, deadline);
    running.stop().await;
}

#[tokio::test]
async fn the_whole_server_stack_answers_a_stalled_body_with_408() {
    // In production the WAF reads a textual body before anything else.
    let deadline = Duration::from_millis(400);
    let app = Server::new(crate::Router::new().route("/upload", axum::routing::post(length)))
        .request_body_timeout(deadline)
        .into_static_app(SecurityConfig::default(), Environment::Production)
        .unwrap();
    let running = start(
        app,
        Limits {
            body_timeout: Some(deadline),
            ..Limits::default()
        },
    )
    .await;
    let mut client = running.connect().await;
    client
        .write_all(upload_head(1000).as_bytes())
        .await
        .unwrap();
    client.write_all(&[b'a'; 500]).await.unwrap();
    let (response, elapsed) = read_until_closed(&mut client).await;
    assert!(response.starts_with("HTTP/1.1 408 "), "{response}");
    assert_near(elapsed, deadline);
    running.stop().await;
}

#[tokio::test]
async fn a_body_still_arriving_is_cut_at_the_deadline_too() {
    let deadline = Duration::from_millis(500);
    let running = start(
        uploads(Some(deadline)),
        Limits {
            body_timeout: Some(deadline),
            ..Limits::default()
        },
    )
    .await;
    let mut client = running.connect().await;
    client.write_all(upload_head(40).as_bytes()).await.unwrap();
    let started = Instant::now();
    for _ in 0..40 {
        if client.write_all(b"a").await.is_err() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
        if started.elapsed() > deadline + Duration::from_millis(300) {
            break;
        }
    }
    let (response, _) = read_until_closed(&mut client).await;
    // The client stopped sending at most 300 ms after the deadline, so
    // without the deadline the server would still be waiting for the body.
    assert_near(started.elapsed(), deadline);
    if cfg!(windows) {
        // The server closes without reading the rest of the body, so the
        // system answers the bytes still arriving with a reset, and a
        // Windows client discards what it had received, the `408`
        // included, when the reset arrives.
        assert!(
            response.is_empty() || response.starts_with("HTTP/1.1 408 "),
            "{response}"
        );
    } else {
        assert!(response.starts_with("HTTP/1.1 408 "), "{response}");
    }
    running.stop().await;
}

/// Sends a 10 KiB body in ten parts, 150 ms apart.
async fn slow_upload(running: &Running) -> String {
    let mut client = running.connect().await;
    client
        .write_all(upload_head(10 * 1024).as_bytes())
        .await
        .unwrap();
    for _ in 0..10 {
        tokio::time::sleep(Duration::from_millis(150)).await;
        client.write_all(&[b'a'; 1024]).await.unwrap();
    }
    read_response(&mut client).await
}

#[tokio::test]
async fn a_slow_but_progressing_upload_succeeds_without_limits() {
    let running = start(uploads(None), Limits::default()).await;
    let response = slow_upload(&running).await;
    assert!(response.starts_with("HTTP/1.1 200 "), "{response}");
    assert!(response.ends_with("\r\n\r\n10240"), "{response}");
    running.stop().await;
}

#[tokio::test]
async fn a_slow_upload_within_every_limit_succeeds() {
    let limits = Limits {
        head_timeout: Some(Duration::from_millis(500)),
        body_timeout: Some(Duration::from_secs(10)),
        max_connections: Some(4),
        drain_timeout: Some(Duration::from_secs(10)),
        write_timeout: Some(Duration::from_secs(10)),
    };
    let running = start(uploads(limits.body_timeout), limits).await;
    // Longer than the head deadline: it stops counting once the head is in.
    let response = slow_upload(&running).await;
    assert!(response.starts_with("HTTP/1.1 200 "), "{response}");
    assert!(response.ends_with("\r\n\r\n10240"), "{response}");
    running.stop().await;
}

#[tokio::test]
async fn work_after_the_body_and_requests_without_one_are_not_cut() {
    let deadline = Duration::from_millis(200);
    let app = apply_body_deadline(
        axum::Router::new()
            .route(
                "/upload",
                axum::routing::post(|body: Bytes| async move {
                    tokio::time::sleep(Duration::from_millis(600)).await;
                    body.len().to_string()
                }),
            )
            .route(
                "/",
                axum::routing::get(|| async {
                    tokio::time::sleep(Duration::from_millis(600)).await;
                    "ok"
                }),
            ),
        deadline,
    );
    let running = start(
        app,
        Limits {
            body_timeout: Some(deadline),
            ..Limits::default()
        },
    )
    .await;
    let mut client = running.connect().await;
    client.write_all(upload_head(3).as_bytes()).await.unwrap();
    client.write_all(b"abc").await.unwrap();
    let response = read_response(&mut client).await;
    assert!(response.ends_with("\r\n\r\n3"), "{response}");
    client.write_all(GET).await.unwrap();
    let response = read_response(&mut client).await;
    assert!(response.ends_with("\r\n\r\nok"), "{response}");
    running.stop().await;
}

#[tokio::test]
async fn a_handler_streaming_the_body_is_answered_408_when_it_stalls() {
    let deadline = Duration::from_millis(300);
    let app = apply_body_deadline(
        axum::Router::new().route(
            "/upload",
            axum::routing::post(|body: axum::body::Body| async move {
                let mut parts = body.into_data_stream();
                let mut received = 0;
                while let Some(part) = parts.next().await {
                    match part {
                        Ok(part) => received += part.len(),
                        Err(_) => {
                            return (axum::http::StatusCode::BAD_REQUEST, "read failed")
                                .into_response();
                        }
                    }
                }
                received.to_string().into_response()
            }),
        ),
        deadline,
    );
    let running = start(
        app,
        Limits {
            body_timeout: Some(deadline),
            ..Limits::default()
        },
    )
    .await;
    let mut client = running.connect().await;
    client
        .write_all(upload_head(1000).as_bytes())
        .await
        .unwrap();
    client.write_all(&[b'a'; 10]).await.unwrap();
    let (response, elapsed) = read_until_closed(&mut client).await;
    assert!(response.starts_with("HTTP/1.1 408 "), "{response}");
    assert_near(elapsed, deadline);
    running.stop().await;
}
