//! Server-sent event streams at their longest lifetime over real loopback
//! connections, with a client that never reads and one that does, on the
//! default server and on the one with limits.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::super::connection_tests::echo;
use super::super::loopback_tests::{GET, PATIENCE, Running, read_response, start};
use super::super::{Limits, StreamEnd};
use super::*;
use crate::realtime::{Channel, RealtimeSse, RealtimeSseConfig};
use axum::body::Body;
use futures_util::{SinkExt, StreamExt};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const LIFETIME: Duration = Duration::from_secs(1);
const MIB: usize = 1024 * 1024;

/// `GET /flood` opens a stream with 30 MiB of events waiting, more than the
/// sockets' buffers hold; `GET /quiet` one without events.
fn events(sse: &RealtimeSse) -> axum::Router {
    let flood = Arc::new(Channel::new("flood", 512));
    let quiet = Arc::new(Channel::new("quiet", 1));
    let (flooded, silent) = (sse.clone(), sse.clone());
    axum::Router::new()
        .route(
            "/flood",
            axum::routing::get(move || async move {
                let receiver = flood.subscribe();
                let payload = "x".repeat(60 * 1024);
                for _ in 0..512 {
                    flood.broadcast("tick", &payload).unwrap();
                }
                flooded.subscribe(receiver)
            }),
        )
        .route(
            "/quiet",
            axum::routing::get(move || async move { silent.subscribe(quiet.subscribe()) }),
        )
        .route(
            "/big",
            axum::routing::get(|| async { vec![b'a'; 32 * MIB] }),
        )
        .route("/ws", axum::routing::get(echo))
        .route("/", axum::routing::get(|| async { "ok" }))
}

fn streams() -> RealtimeSse {
    RealtimeSse::new(RealtimeSseConfig::new().with_max_lifetime(LIFETIME))
}

/// Waits until `sse` has `count` open streams.
async fn wait_for_open(sse: &RealtimeSse, count: usize) {
    tokio::time::timeout(PATIENCE, async {
        while sse.open_connections() != count {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("{} streams open, not {count}", sse.open_connections()));
}

/// Sends `GET /flood`, never reads, and waits for the stream to end.
async fn stall(running: &Running, sse: &RealtimeSse) {
    let mut client = running.connect().await;
    let sent = std::time::Instant::now();
    client
        .write_all(b"GET /flood HTTP/1.1\r\nHost: localhost\r\n\r\n")
        .await
        .unwrap();
    wait_for_open(sse, 1).await;
    wait_for_open(sse, 0).await;
    let elapsed = sent.elapsed();
    assert!(elapsed >= LIFETIME, "{elapsed:?}");

    // The connection closed in the middle of the stream: what the client
    // then reads has no final chunk and is not the whole stream.
    let mut received = Vec::new();
    let _ = tokio::time::timeout(PATIENCE, client.read_to_end(&mut received))
        .await
        .expect("the connection is closed");
    assert!(received.len() < 30 * MIB, "{}", received.len());
    assert!(!received.ends_with(b"\r\n0\r\n\r\n"));
}

#[tokio::test]
async fn a_stream_whose_client_never_reads_ends_at_its_lifetime() {
    let sse = streams();
    let running = start(events(&sse), Limits::default()).await;
    stall(&running, &sse).await;
    // Nothing is left for the shutdown to wait for.
    let drained = running.stop().await;
    assert!(drained < PATIENCE, "{drained:?}");
}

#[tokio::test]
async fn the_limited_server_ends_it_too_and_frees_its_place() {
    let sse = streams();
    let limits = Limits {
        max_connections: Some(1),
        ..Limits::default()
    };
    let running = start(events(&sse), limits).await;
    stall(&running, &sse).await;
    let mut next = running.connect().await;
    next.write_all(GET).await.unwrap();
    assert!(read_response(&mut next).await.starts_with("HTTP/1.1 200 "));
    drop(next);
    running.stop().await;
}

/// A client that reads gets the end of its stream, and its connection then
/// carries a response of any length: the end was the stream's.
#[tokio::test]
async fn a_read_stream_ends_cleanly_and_its_connection_serves_on() {
    for limits in [
        Limits::default(),
        Limits {
            max_connections: Some(4),
            ..Limits::default()
        },
    ] {
        let sse = streams();
        let running = start(events(&sse), limits).await;
        let mut client = running.connect().await;
        let sent = std::time::Instant::now();
        client
            .write_all(b"GET /quiet HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .await
            .unwrap();
        let mut received = Vec::new();
        while !received.ends_with(b"\r\n0\r\n\r\n") {
            let read = tokio::time::timeout(PATIENCE, client.read_buf(&mut received))
                .await
                .expect("the stream ends")
                .unwrap();
            assert_ne!(read, 0, "closed before the final chunk");
        }
        assert!(sent.elapsed() >= LIFETIME);

        client
            .write_all(b"GET /big HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            .await
            .unwrap();
        // The server's writes wait for this client well past the old end.
        tokio::time::sleep(Duration::from_millis(500)).await;
        let mut big = Vec::new();
        tokio::time::timeout(PATIENCE * 4, client.read_to_end(&mut big))
            .await
            .expect("the whole response")
            .unwrap();
        assert!(big.len() > 32 * MIB, "{}", big.len());
        running.stop().await;
    }
}

#[tokio::test]
async fn the_default_server_still_upgrades_connections() {
    let running = start(events(&streams()), Limits::default()).await;
    let (mut socket, response) = tokio_tungstenite::client_async(
        format!("ws://{}/ws", running.address),
        running.connect().await,
    )
    .await
    .unwrap();
    assert_eq!(response.status(), 101);
    socket
        .send(tokio_tungstenite::tungstenite::Message::text("hello"))
        .await
        .unwrap();
    let echoed = tokio::time::timeout(PATIENCE, socket.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(echoed.into_text().unwrap().as_str(), "hello");
    drop(socket);
    running.stop().await;
}

#[tokio::test]
async fn only_http1_responses_set_and_clear_the_end() {
    let at = Instant::now() + LIFETIME;
    let app = axum::Router::new()
        .route(
            "/stream",
            axum::routing::get(move || async move {
                let mut response = Response::new(Body::empty());
                response.extensions_mut().insert(StreamEnd(at));
                response
            }),
        )
        .route(
            "/peer",
            axum::routing::get(|ConnectInfo(peer): ConnectInfo<SocketAddr>| async move {
                peer.to_string()
            }),
        );
    let end = Arc::new(ConnectionEnd::new());
    let peer: SocketAddr = "192.0.2.7:4000".parse().unwrap();
    let mut service = connection_service(app, peer, Arc::clone(&end));
    let request = |path: &str, version: Version| {
        Request::builder()
            .uri(path)
            .version(version)
            .body(Body::empty())
            .unwrap()
    };
    service
        .call(request("/stream", Version::HTTP_2))
        .await
        .unwrap();
    assert_eq!(end.get(), None);
    service
        .call(request("/stream", Version::HTTP_11))
        .await
        .unwrap();
    assert_eq!(end.get(), Some(at));
    let response = service
        .call(request("/peer", Version::HTTP_11))
        .await
        .unwrap();
    assert_eq!(end.get(), None);
    let body = axum::body::to_bytes(response.into_body(), 64)
        .await
        .unwrap();
    assert_eq!(body, "192.0.2.7:4000");
}

/// Never has room for a byte.
struct Full;

impl AsyncWrite for Full {
    fn poll_write(self: Pin<&mut Self>, _: &mut Context<'_>, _: &[u8]) -> Poll<io::Result<usize>> {
        Poll::Pending
    }

    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Err(io::Error::other("flush")))
    }

    fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Err(io::Error::other("shutdown")))
    }
}

#[tokio::test(start_paused = true)]
async fn a_waiting_write_fails_at_the_end_of_the_current_response_only() {
    let mut stream = Ending::new(Full);
    let end = stream.end();
    let day = Duration::from_secs(86_400);
    let within = |limit: Duration| async move { Instant::now() + limit };

    // Without an end a write waits for ever.
    assert!(tokio::time::timeout(day, stream.write(b"a")).await.is_err());

    end.set(Some(StreamEnd(within(LIFETIME).await)));
    assert!(
        tokio::time::timeout(LIFETIME / 2, stream.write(b"a"))
            .await
            .is_err()
    );
    // The next response has a later end, which replaces the first.
    let later = within(LIFETIME * 5).await;
    end.set(Some(StreamEnd(later)));
    let error = stream.write(b"a").await.unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::TimedOut);
    assert!(Instant::now() >= later && Instant::now() < later + LIFETIME);
    // A vectored write fails the same way, at once after the end.
    let failed = tokio::time::timeout(LIFETIME, stream.write_vectored(&[io::IoSlice::new(b"a")]))
        .await
        .expect("no wait after the end");
    assert_eq!(failed.unwrap_err().kind(), io::ErrorKind::TimedOut);
    end.set(None);
    assert!(tokio::time::timeout(day, stream.write(b"a")).await.is_err());

    // Everything else is the stream's own answer.
    assert!(!stream.is_write_vectored());
    let (vectored, _other) = tokio::io::duplex(1);
    assert!(Ending::new(vectored).is_write_vectored());
    assert_eq!(stream.flush().await.unwrap_err().to_string(), "flush");
    assert_eq!(stream.shutdown().await.unwrap_err().to_string(), "shutdown");
}
