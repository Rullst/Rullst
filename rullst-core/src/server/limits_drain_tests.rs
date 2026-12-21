//! Shutdown over real loopback connections: the drain deadline, the drain
//! without one, and response streams.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::loopback_tests::{GET, PATIENCE, assert_near, read_until_closed, start};
use super::*;
use axum::extract::State;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::Notify;

#[derive(Clone)]
struct Slow {
    started: Arc<Notify>,
    dropped: Arc<AtomicBool>,
    duration: Duration,
}

struct SetOnDrop(Arc<AtomicBool>);

impl Drop for SetOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

async fn slow(State(slow): State<Slow>) -> &'static str {
    let _guard = SetOnDrop(slow.dropped.clone());
    slow.started.notify_one();
    tokio::time::sleep(slow.duration).await;
    "done"
}

fn slow_app(duration: Duration) -> (axum::Router, Slow) {
    let state = Slow {
        started: Arc::new(Notify::new()),
        dropped: Arc::new(AtomicBool::new(false)),
        duration,
    };
    let app = axum::Router::new()
        .route("/", axum::routing::get(slow))
        .with_state(state.clone());
    (app, state)
}

#[tokio::test]
async fn the_drain_deadline_ends_a_slow_handler() {
    let deadline = Duration::from_millis(400);
    let (app, state) = slow_app(Duration::from_secs(60));
    let running = start(
        app,
        Limits {
            drain_timeout: Some(deadline),
            ..Limits::default()
        },
    )
    .await;
    let mut client = running.connect().await;
    client.write_all(GET).await.unwrap();
    state.started.notified().await;

    let captured = Captured::default();
    let _logging = tracing::subscriber::set_default(
        tracing_subscriber::fmt()
            .with_writer(captured.clone())
            .with_ansi(false)
            .finish(),
    );
    let elapsed = running.stop().await;
    assert_near(elapsed, deadline);
    assert!(
        state.dropped.load(Ordering::SeqCst),
        "the handler was dropped"
    );
    assert!(
        captured
            .text()
            .contains("the shutdown drain deadline of 400ms passed; closing the connections still open connections=1"),
        "{}",
        captured.text()
    );
    let (response, _) = read_until_closed(&mut client).await;
    assert_eq!(response, "", "the connection closed without a response");
}

#[tokio::test]
async fn without_a_drain_deadline_shutdown_waits_for_the_handler() {
    let (app, state) = slow_app(Duration::from_millis(700));
    let running = start(
        app,
        Limits {
            max_connections: Some(4),
            ..Limits::default()
        },
    )
    .await;
    let mut client = running.connect().await;
    client.write_all(GET).await.unwrap();
    state.started.notified().await;

    let elapsed = running.stop().await;
    assert!(elapsed >= Duration::from_millis(500), "{elapsed:?}");
    let (response, _) = read_until_closed(&mut client).await;
    assert!(response.starts_with("HTTP/1.1 200 "), "{response}");
    assert!(response.ends_with("\r\n\r\ndone"), "{response}");
}

/// Collects what `tracing` writes on this thread.
#[derive(Clone, Default)]
pub(super) struct Captured(Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for Captured {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Captured {
    type Writer = Captured;
    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

impl Captured {
    pub(super) fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().unwrap()).into_owned()
    }
}

#[tokio::test]
async fn a_drain_deadline_lets_a_request_that_ends_in_time_finish() {
    // The test runtime has one thread, so the connection tasks log here too.
    let captured = Captured::default();
    let _logging = tracing::subscriber::set_default(
        tracing_subscriber::fmt()
            .with_writer(captured.clone())
            .with_ansi(false)
            .finish(),
    );
    let (app, state) = slow_app(Duration::from_millis(300));
    let running = start(
        app,
        Limits {
            drain_timeout: Some(Duration::from_secs(10)),
            ..Limits::default()
        },
    )
    .await;
    let mut client = running.connect().await;
    client.write_all(GET).await.unwrap();
    state.started.notified().await;

    let elapsed = running.stop().await;
    assert!(elapsed < Duration::from_secs(5), "{elapsed:?}");
    let (response, _) = read_until_closed(&mut client).await;
    assert!(response.ends_with("\r\n\r\ndone"), "{response}");
    assert!(
        !captured.text().contains("drain deadline"),
        "{}",
        captured.text()
    );
}

/// An event every 100 ms, `count` times, or forever without a count.
fn events(count: Option<usize>) -> axum::Router {
    axum::Router::new().route(
        "/events",
        axum::routing::get(move || async move {
            let stream = futures_util::stream::unfold(0_usize, move |sent| async move {
                if count.is_some_and(|count| sent == count) {
                    return None;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
                let event = axum::response::sse::Event::default().data(sent.to_string());
                Some((Ok::<_, std::convert::Infallible>(event), sent + 1))
            });
            axum::response::sse::Sse::new(stream)
        }),
    )
}

const EVENTS: &[u8] = b"GET /events HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n";

#[tokio::test]
async fn an_event_stream_outlives_the_body_deadline() {
    let deadline = Duration::from_millis(200);
    let running = start(
        apply_body_deadline(events(Some(8)), deadline),
        Limits {
            body_timeout: Some(deadline),
            ..Limits::default()
        },
    )
    .await;
    let mut client = running.connect().await;
    client.write_all(EVENTS).await.unwrap();
    let (response, elapsed) = read_until_closed(&mut client).await;
    assert!(response.starts_with("HTTP/1.1 200 "), "{response}");
    assert!(response.contains("data: 7"), "{response}");
    assert!(elapsed >= Duration::from_millis(700), "{elapsed:?}");
    running.stop().await;
}

#[tokio::test]
async fn the_drain_deadline_cuts_an_endless_event_stream() {
    let deadline = Duration::from_millis(400);
    let running = start(
        events(None),
        Limits {
            drain_timeout: Some(deadline),
            ..Limits::default()
        },
    )
    .await;
    let mut client = running.connect().await;
    client.write_all(EVENTS).await.unwrap();
    let mut first = [0_u8; 32];
    let read = tokio::time::timeout(PATIENCE, client.read(&mut first))
        .await
        .unwrap()
        .unwrap();
    assert!(read > 0);
    let elapsed = running.stop().await;
    assert_near(elapsed, deadline);
    let (_, closed_after) = read_until_closed(&mut client).await;
    assert!(closed_after < PATIENCE);
}
