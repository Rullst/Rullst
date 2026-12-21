//! The response write-stall limit over real loopback connections: a client
//! that never reads, a slow but steady reader, a quiet event stream and
//! WebSocket connections.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::connection_tests::echo;
use super::drain_tests::Captured;
use super::loopback_tests::{GET, PATIENCE, read_response, silent, start};
use super::*;
use axum::extract::ws::{Message, WebSocketUpgrade};
use axum::response::Response;
use futures_util::{SinkExt, StreamExt};
use std::time::Instant;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const MIB: usize = 1024 * 1024;

/// `GET /big` answers `size` bytes; `GET /` answers `ok`.
fn downloads(size: usize) -> axum::Router {
    axum::Router::new()
        .route(
            "/big",
            axum::routing::get(move || async move { vec![b'a'; size] }),
        )
        .route("/", axum::routing::get(|| async { "ok" }))
}

fn limits(write_timeout: Duration, max_connections: usize) -> Limits {
    Limits {
        write_timeout: Some(write_timeout),
        max_connections: Some(max_connections),
        ..Limits::default()
    }
}

const BIG: &[u8] = b"GET /big HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n";

#[tokio::test]
async fn a_client_that_never_reads_is_closed_and_frees_its_place() {
    // The test runtime has one thread, so the connection tasks log here too.
    let captured = Captured::default();
    let _logging = tracing::subscriber::set_default(
        tracing_subscriber::fmt()
            .with_max_level(tracing::Level::DEBUG)
            .with_writer(captured.clone())
            .with_ansi(false)
            .finish(),
    );
    let stall = Duration::from_millis(400);
    let running = start(downloads(64 * MIB), limits(stall, 1)).await;
    let mut reader_that_stopped = running.connect().await;
    reader_that_stopped.write_all(BIG).await.unwrap();
    let started = Instant::now();

    let mut waiting = running.connect().await;
    waiting.write_all(GET).await.unwrap();
    let response = read_response(&mut waiting).await;
    assert!(response.starts_with("HTTP/1.1 200 "), "{response}");
    assert!(
        started.elapsed() + Duration::from_millis(50) >= stall,
        "served after {:?}, before the stall limit",
        started.elapsed()
    );
    let logged = captured.text();
    assert!(
        logged.contains(
            "closing a connection whose client took no response bytes within the \
             write-stall limit of 400ms"
        ),
        "{logged}"
    );
    assert!(!logged.contains("127.0.0.1"), "no client address: {logged}");
    drop(reader_that_stopped);
    running.stop().await;
}

#[tokio::test]
async fn without_the_limit_a_client_that_never_reads_keeps_its_place() {
    let running = start(
        downloads(64 * MIB),
        Limits {
            max_connections: Some(1),
            ..Limits::default()
        },
    )
    .await;
    let mut reader_that_stopped = running.connect().await;
    reader_that_stopped.write_all(BIG).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    let mut waiting = running.connect().await;
    waiting.write_all(GET).await.unwrap();
    assert!(silent(&mut waiting).await, "the place is still held");
    drop(reader_that_stopped);
    assert!(
        read_response(&mut waiting)
            .await
            .starts_with("HTTP/1.1 200 ")
    );
    running.stop().await;
}

#[tokio::test]
async fn a_slow_but_steady_reader_gets_the_whole_response() {
    // The stall clock restarts when the system reports room in the send
    // buffer, which Linux does once about a third of it is free (up to
    // about 1.4 MiB with its default 4 MiB maximum); the reader below
    // takes that in about 300 ms, well within the limit even on a loaded
    // machine, and the whole response takes longer than the limit.
    let stall = Duration::from_millis(1500);
    let size = 16 * MIB;
    let running = start(downloads(size), limits(stall, 4)).await;
    let mut client = running.connect().await;
    client.write_all(BIG).await.unwrap();
    let started = Instant::now();
    let mut received = 0;
    let mut buffer = vec![0_u8; 256 * 1024];
    loop {
        let read = tokio::time::timeout(PATIENCE, client.read(&mut buffer))
            .await
            .expect("the response keeps coming")
            .unwrap();
        if read == 0 {
            break;
        }
        received += read;
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(received > size, "{received} bytes, head included");
    // Longer in total than the stall limit: only a stall counts.
    assert!(started.elapsed() > stall, "{:?}", started.elapsed());
    running.stop().await;
}

#[tokio::test]
async fn a_quiet_event_stream_is_not_closed() {
    let app = axum::Router::new().route(
        "/events",
        axum::routing::get(|| async {
            let stream = futures_util::stream::unfold(0_usize, |sent| async move {
                if sent == 3 {
                    return None;
                }
                tokio::time::sleep(Duration::from_millis(700)).await;
                let event = axum::response::sse::Event::default().data(sent.to_string());
                Some((Ok::<_, std::convert::Infallible>(event), sent + 1))
            });
            axum::response::sse::Sse::new(stream)
        }),
    );
    let running = start(app, limits(Duration::from_millis(300), 4)).await;
    let mut client = running.connect().await;
    client
        .write_all(b"GET /events HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .await
        .unwrap();
    let mut received = Vec::new();
    tokio::time::timeout(PATIENCE, client.read_to_end(&mut received))
        .await
        .expect("the stream ends")
        .unwrap();
    let text = String::from_utf8_lossy(&received);
    assert!(text.contains("data: 2"), "{text}");
    running.stop().await;
}

#[tokio::test]
async fn a_websocket_whose_client_reads_is_not_closed() {
    let stall = Duration::from_millis(300);
    let running = start(
        axum::Router::new().route("/ws", axum::routing::get(echo)),
        limits(stall, 4),
    )
    .await;
    let (mut socket, _) = tokio_tungstenite::client_async(
        format!("ws://{}/ws", running.address),
        running.connect().await,
    )
    .await
    .unwrap();
    for message in ["first", "after a quiet while"] {
        socket
            .send(tokio_tungstenite::tungstenite::Message::text(message))
            .await
            .unwrap();
        let echoed = tokio::time::timeout(PATIENCE, socket.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert_eq!(echoed.into_text().unwrap().as_str(), message);
        tokio::time::sleep(stall * 2).await;
    }
    socket.close(None).await.unwrap();
    running.stop().await;
}

/// Sends 1 MiB messages until the connection fails.
async fn flood(upgrade: WebSocketUpgrade) -> Response {
    upgrade.on_upgrade(|mut socket| async move {
        let message = vec![b'a'; MIB];
        while socket
            .send(Message::Binary(message.clone().into()))
            .await
            .is_ok()
        {}
    })
}

#[tokio::test]
async fn a_websocket_whose_client_stops_reading_is_closed() {
    let stall = Duration::from_millis(400);
    let running = start(
        axum::Router::new()
            .route("/flood", axum::routing::get(flood))
            .route("/", axum::routing::get(|| async { "ok" })),
        limits(stall, 1),
    )
    .await;
    let (socket, response) = tokio_tungstenite::client_async(
        format!("ws://{}/flood", running.address),
        running.connect().await,
    )
    .await
    .unwrap();
    assert_eq!(response.status(), 101);

    let mut waiting = running.connect().await;
    waiting.write_all(GET).await.unwrap();
    assert!(
        read_response(&mut waiting)
            .await
            .starts_with("HTTP/1.1 200 ")
    );
    drop(socket);
    running.stop().await;
}
