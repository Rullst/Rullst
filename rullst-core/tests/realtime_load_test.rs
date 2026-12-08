//! Concurrent load, fanout, backpressure, tenant-isolation, and abrupt-drop
//! tests for `rullst_core::realtime` and `rullst_core::ws`.
#![cfg(not(target_arch = "wasm32"))]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use axum::body::Body;
use axum::extract::ws::{WebSocket as AxumWebSocket, WebSocketUpgrade};
use futures_util::StreamExt;
use rullst_core::realtime::{
    BroadcastManager, PresenceTracker, RealtimeSse, RealtimeSseConfig, TenantRealtime,
};
use rullst_core::security::TenantContext;
use rullst_core::ws::WebSocket;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message;

type SseStream = futures_util::stream::BoxStream<'static, Result<axum::body::Bytes, axum::Error>>;

const DEADLINE: Duration = Duration::from_secs(10);

fn sse_chunks(response: axum::response::Response) -> SseStream {
    Body::new(response.into_body()).into_data_stream().boxed()
}

async fn next_sse_text(stream: &mut SseStream) -> Option<String> {
    let chunk = tokio::time::timeout(DEADLINE, stream.next())
        .await
        .expect("SSE stream chunk within deadline")?;
    Some(String::from_utf8(chunk.expect("valid bytes").to_vec()).expect("UTF-8 SSE chunk"))
}

async fn open_admitted_sse(response: axum::response::Response) -> SseStream {
    assert_eq!(response.status(), axum::http::StatusCode::OK);
    let mut stream = sse_chunks(response);
    assert_eq!(
        next_sse_text(&mut stream).await.as_deref(),
        Some("retry: 1000\n\n")
    );
    stream
}

#[tokio::test]
async fn sse_high_fanout_and_slow_consumer_backpressure() {
    let manager = Arc::new(BroadcastManager::new());
    let sse = Arc::new(RealtimeSse::new(RealtimeSseConfig::new()));

    let mut slow_stream = open_admitted_sse(sse.channel(&manager, "feed")).await;

    let mut fast_handles = Vec::with_capacity(23);
    for _ in 0..23 {
        let mut stream = open_admitted_sse(sse.channel(&manager, "feed")).await;
        fast_handles.push(tokio::spawn(async move {
            let mut received = 0usize;
            while let Some(frame) = next_sse_text(&mut stream).await {
                if frame.contains("event: tick") {
                    received += 1;
                    if received == 250 {
                        break;
                    }
                }
            }
            (received, stream)
        }));
    }

    assert_eq!(sse.open_connections(), 24);

    // Yield briefly between batches so fast consumers drain the 100-message ring cleanly
    // while `slow_stream` ignores every frame and falls behind (> 100 gap).
    for batch in 0..5 {
        for idx in 0..50 {
            let seq = batch * 50 + idx;
            manager
                .publish("feed", "tick", &format!("{{\"seq\":{seq}}}"))
                .expect("publish frame");
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }

    let mut held_streams = Vec::with_capacity(23);
    for handle in fast_handles {
        let (count, stream) = tokio::time::timeout(DEADLINE, handle)
            .await
            .expect("fast consumer finished")
            .expect("fast consumer task panicked");
        assert_eq!(count, 250, "fast consumers must not drop frames");
        held_streams.push(stream);
    }

    // Slow consumer lagged past broadcast capacity: stream ends cleanly instead of blocking writers.
    assert_eq!(next_sse_text(&mut slow_stream).await, None);
    drop(slow_stream);
    drop(held_streams);

    assert_eq!(
        sse.open_connections(),
        0,
        "all SSE connection permits must be released after drop"
    );
}

#[tokio::test]
async fn sse_tenant_isolation_and_churn_releases_connections() {
    let manager = Arc::new(BroadcastManager::new());
    let sse = Arc::new(RealtimeSse::new(RealtimeSseConfig::new()));

    let mut handles = Vec::with_capacity(12);
    for tenant_idx in 0..12 {
        let manager = Arc::clone(&manager);
        let sse = Arc::clone(&sse);
        handles.push(tokio::spawn(async move {
            let ctx = TenantContext::try_new(format!("tenant-{tenant_idx}")).unwrap();
            let tenant_rt = TenantRealtime::from_context(manager, &ctx);
            let rx = tenant_rt.subscribe("updates").unwrap();
            let mut stream = open_admitted_sse(sse.subscribe(rx)).await;

            for msg_idx in 0..5 {
                let expected = format!("only-for-tenant-{tenant_idx}-msg-{msg_idx}");
                tenant_rt.publish("updates", "note", &expected).unwrap();
                let frame = next_sse_text(&mut stream)
                    .await
                    .expect("tenant message delivered");
                assert!(
                    frame.contains(&expected),
                    "cross-tenant mismatch for tenant {tenant_idx}: {frame:?}"
                );
            }
            drop(stream);
        }));
    }

    for handle in handles {
        tokio::time::timeout(DEADLINE, handle)
            .await
            .expect("tenant task timely")
            .expect("tenant task panicked");
    }
    assert_eq!(sse.open_connections(), 0);
}

#[tokio::test]
async fn presence_tracker_concurrent_churn_leaves_zero_orphans() {
    let tracker = Arc::new(PresenceTracker::new());
    let joined_barrier = Arc::new(tokio::sync::Barrier::new(24));
    let checked_barrier = Arc::new(tokio::sync::Barrier::new(24));

    let mut handles = Vec::with_capacity(24);
    for worker in 0..24 {
        let tracker = Arc::clone(&tracker);
        let joined_barrier = Arc::clone(&joined_barrier);
        let checked_barrier = Arc::clone(&checked_barrier);
        handles.push(tokio::spawn(async move {
            let room = format!("room-{}", worker % 4);
            let user = format!("user-{}", worker % 12);
            // Each worker opens 2 overlapping connections.
            tracker.user_joined(&room, &user);
            tracker.user_joined(&room, &user);
            joined_barrier.wait().await;

            assert_eq!(tracker.count_online(&room), 3);
            checked_barrier.wait().await;

            tracker.user_left(&room, &user);
            tracker.user_left(&room, &user);
        }));
    }

    for handle in handles {
        tokio::time::timeout(DEADLINE, handle)
            .await
            .expect("presence worker timely")
            .expect("presence worker panicked");
    }

    for room_idx in 0..4 {
        assert_eq!(tracker.count_online(&format!("room-{room_idx}")), 0);
    }
}

#[tokio::test]
async fn websocket_concurrent_fanout_backpressure_and_abrupt_drop() {
    let manager = Arc::new(BroadcastManager::new());
    let active_handlers = Arc::new(AtomicUsize::new(0));

    let app_manager = Arc::clone(&manager);
    let app_active = Arc::clone(&active_handlers);
    let app = axum::Router::new().route(
        "/ws",
        axum::routing::get(move |upgrade: WebSocketUpgrade| {
            let manager = Arc::clone(&app_manager);
            let active = Arc::clone(&app_active);
            async move {
                upgrade.on_upgrade(move |socket: AxumWebSocket| async move {
                    active.fetch_add(1, Ordering::SeqCst);
                    let mut rx = manager.get_or_create("ws-load").subscribe();
                    let mut ws = WebSocket::new(socket);
                    while let Ok(msg) = rx.recv().await {
                        if ws.send_text(msg.payload).await.is_err() {
                            break;
                        }
                    }
                    active.fetch_sub(1, Ordering::SeqCst);
                })
            }
        }),
    );

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    let url = format!("ws://{addr}/ws");

    let mut clients = Vec::with_capacity(12);
    for _ in 0..12 {
        let (ws_stream, _) = tokio::time::timeout(DEADLINE, tokio_tungstenite::connect_async(&url))
            .await
            .expect("connect timeout")
            .expect("connect failed");
        clients.push(ws_stream);
    }
    tokio::time::timeout(DEADLINE, async {
        while active_handlers.load(Ordering::SeqCst) < 12 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("all 12 WebSocket handlers must subscribe before burst");

    // Send an initial burst to all 12 clients.
    for seq in 0..20 {
        manager
            .publish("ws-load", "msg", &format!("burst-1-{seq}"))
            .unwrap();
    }
    tokio::time::sleep(Duration::from_millis(10)).await;

    // Abruptly drop the first 2 clients mid-stream without clean Close handshakes.
    drop(clients.drain(..2));

    // Continue publishing 80 more frames to the 10 surviving clients.
    let mut live_tasks = Vec::with_capacity(10);
    for mut client in clients {
        live_tasks.push(tokio::spawn(async move {
            let mut seen = 0usize;
            while let Some(frame) = tokio::time::timeout(DEADLINE, client.next())
                .await
                .expect("ws read timeout")
            {
                if let Ok(Message::Text(_)) = frame {
                    seen += 1;
                    if seen == 100 {
                        break;
                    }
                }
            }
            seen
        }));
    }

    for seq in 20..100 {
        manager
            .publish("ws-load", "msg", &format!("burst-2-{seq}"))
            .unwrap();
        tokio::task::yield_now().await;
    }

    for task in live_tasks {
        let seen = tokio::time::timeout(DEADLINE, task)
            .await
            .expect("ws client finish timeout")
            .expect("ws client task panic");
        assert_eq!(seen, 100);
    }

    // Wake disconnected handlers from rx.recv() so they observe closed sockets and exit cleanly.
    tokio::time::timeout(DEADLINE, async {
        while active_handlers.load(Ordering::SeqCst) > 0 {
            let _ = manager.publish("ws-load", "msg", "close-check");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("all WebSocket server tasks must exit after client disconnect");

    server.abort();
}
