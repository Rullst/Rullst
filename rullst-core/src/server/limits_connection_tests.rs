//! The head deadline and the connection limit over real loopback
//! connections, including an upgraded WebSocket.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::drain_tests::Captured;
use super::loopback_tests::{
    GET, PATIENCE, assert_near, read_response, read_until_closed, silent, start, uploads,
};
use super::*;
use axum::extract::ws::{Message, WebSocketUpgrade};
use axum::response::Response;
use futures_util::{SinkExt, StreamExt};
use tokio::io::AsyncWriteExt;

#[tokio::test]
async fn a_stalled_head_and_an_idle_connection_close_at_the_head_deadline() {
    let deadline = Duration::from_millis(400);
    let running = start(
        uploads(None),
        Limits {
            head_timeout: Some(deadline),
            ..Limits::default()
        },
    )
    .await;

    let mut nothing = running.connect().await;
    let mut partial = running.connect().await;
    partial
        .write_all(b"GET / HTTP/1.1\r\nHost: loc")
        .await
        .unwrap();
    let (nothing, partial) = tokio::join!(
        read_until_closed(&mut nothing),
        read_until_closed(&mut partial)
    );
    for (response, elapsed) in [nothing, partial] {
        assert_eq!(response, "", "closed without a response");
        assert_near(elapsed, deadline);
    }

    let mut idle = running.connect().await;
    idle.write_all(GET).await.unwrap();
    assert!(read_response(&mut idle).await.starts_with("HTTP/1.1 200 "));
    let (response, elapsed) = read_until_closed(&mut idle).await;
    assert_eq!(response, "");
    assert_near(elapsed, deadline);
    running.stop().await;
}

#[tokio::test]
async fn without_a_head_deadline_an_idle_connection_stays_open() {
    let running = start(
        uploads(None),
        Limits {
            max_connections: Some(4),
            ..Limits::default()
        },
    )
    .await;
    let mut idle = running.connect().await;
    tokio::time::sleep(Duration::from_millis(700)).await;
    idle.write_all(GET).await.unwrap();
    assert!(read_response(&mut idle).await.starts_with("HTTP/1.1 200 "));
    running.stop().await;
}

#[tokio::test]
async fn the_connection_limit_holds_until_a_connection_closes() {
    let running = start(
        uploads(None),
        Limits {
            max_connections: Some(2),
            ..Limits::default()
        },
    )
    .await;
    let mut first = running.connect().await;
    let mut second = running.connect().await;
    for stream in [&mut first, &mut second] {
        stream.write_all(GET).await.unwrap();
        assert!(read_response(stream).await.starts_with("HTTP/1.1 200 "));
    }

    let mut third = running.connect().await;
    third.write_all(GET).await.unwrap();
    assert!(silent(&mut third).await, "a third connection is not served");

    drop(first);
    assert!(read_response(&mut third).await.starts_with("HTTP/1.1 200 "));
    running.stop().await;
}

pub(super) async fn echo(upgrade: WebSocketUpgrade) -> Response {
    upgrade.on_upgrade(|mut socket| async move {
        while let Some(Ok(message)) = socket.recv().await {
            if matches!(message, Message::Close(_)) || socket.send(message).await.is_err() {
                break;
            }
        }
    })
}

#[tokio::test]
async fn a_websocket_keeps_its_place_and_is_not_cut_by_the_body_deadline() {
    let deadline = Duration::from_millis(200);
    let app = apply_body_deadline(
        axum::Router::new()
            .route("/ws", axum::routing::get(echo))
            .route("/", axum::routing::get(|| async { "ok" })),
        deadline,
    );
    let running = start(
        app,
        Limits {
            body_timeout: Some(deadline),
            max_connections: Some(1),
            ..Limits::default()
        },
    )
    .await;
    let (mut socket, response) = tokio_tungstenite::client_async(
        format!("ws://{}/ws", running.address),
        running.connect().await,
    )
    .await
    .unwrap();
    assert_eq!(response.status(), 101);

    let mut waiting = running.connect().await;
    waiting.write_all(GET).await.unwrap();
    assert!(
        silent(&mut waiting).await,
        "the upgraded connection holds the place"
    );

    tokio::time::sleep(deadline * 2).await;
    socket
        .send(tokio_tungstenite::tungstenite::Message::text("still here"))
        .await
        .unwrap();
    let echoed = tokio::time::timeout(PATIENCE, socket.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(echoed.into_text().unwrap().as_str(), "still here");

    socket.close(None).await.unwrap();
    drop(socket);
    assert!(
        read_response(&mut waiting)
            .await
            .starts_with("HTTP/1.1 200 ")
    );
    running.stop().await;
}

#[tokio::test]
async fn the_limited_loop_speaks_http1_only() {
    let running = start(
        uploads(None),
        Limits {
            max_connections: Some(4),
            ..Limits::default()
        },
    )
    .await;
    let captured = Captured::default();
    let _logging = tracing::subscriber::set_default(
        tracing_subscriber::fmt()
            .with_writer(captured.clone())
            .with_ansi(false)
            .finish(),
    );
    // Another request that hyper cannot parse is not reported.
    let mut client = running.connect().await;
    client.write_all(b"not HTTP\r\n\r\n").await.unwrap();
    read_until_closed(&mut client).await;
    assert_eq!(captured.text(), "");
    for _ in 0..2 {
        let mut client = running.connect().await;
        client
            .write_all(b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n\x00\x00\x00\x04\x00\x00\x00\x00\x00")
            .await
            .unwrap();
        let (response, _) = read_until_closed(&mut client).await;
        assert_eq!(response, "", "closed without an HTTP/2 answer");
    }
    running.stop().await;
    let logged = captured.text();
    assert_eq!(
        logged.matches("HTTP/2 over cleartext").count(),
        1,
        "{logged}"
    );
}
