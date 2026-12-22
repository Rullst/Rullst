//! Measures the cost of fanning one channel out to many Server-Sent Events
//! streams. Ignored by default; run it in release mode:
//!
//! ```text
//! cargo test -p rullst-core --release --test realtime_fanout_cost -- --ignored --nocapture
//! ```
#![cfg(not(target_arch = "wasm32"))]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use axum::body::Body;
use futures_util::StreamExt;
use rullst_core::realtime::{BroadcastManager, RealtimeSse, RealtimeSseConfig};
use std::sync::Arc;
use std::time::{Duration, Instant};

const MESSAGES: usize = 20;
const ROUNDS: usize = 5;

/// A 64 KiB HTML fragment with a line break every 80 bytes.
fn payload() -> String {
    let line = format!(
        "{}\n",
        "<p>x</p>".repeat(10).chars().take(79).collect::<String>()
    );
    let mut text = line.repeat(64 * 1024 / line.len());
    text.truncate(64 * 1024);
    text
}

/// Wall time from the first publish until every stream has read every
/// message.
async fn one_round(subscribers: usize, payload: &str) -> Duration {
    let manager = Arc::new(BroadcastManager::new());
    let sse = RealtimeSse::new(RealtimeSseConfig::new().with_max_connections(subscribers));
    let mut readers = Vec::with_capacity(subscribers);
    for _ in 0..subscribers {
        let mut body = Body::new(sse.channel(&manager, "fan").into_body()).into_data_stream();
        // The leading `retry:` field.
        body.next().await.expect("retry").expect("bytes");
        readers.push(tokio::spawn(async move {
            let mut events = 0;
            while events < MESSAGES {
                let chunk = body.next().await.expect("open").expect("bytes");
                if chunk.starts_with(b"event: ") {
                    events += 1;
                }
            }
        }));
    }
    let started = Instant::now();
    for _ in 0..MESSAGES {
        assert_eq!(manager.publish("fan", "fragment", payload), Ok(subscribers));
    }
    for reader in readers {
        reader.await.expect("reader");
    }
    started.elapsed()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "measurement; run with --release --ignored --nocapture"]
async fn sse_fanout_cost() {
    let payload = payload();
    for subscribers in [64, 256, 1_024] {
        let mut times: Vec<Duration> = Vec::with_capacity(ROUNDS);
        for _ in 0..ROUNDS {
            times.push(one_round(subscribers, &payload).await);
        }
        times.sort();
        let median = times[ROUNDS / 2];
        let delivered = (subscribers * MESSAGES) as f64;
        println!(
            "subscribers={subscribers} messages={MESSAGES} payload={} B median={:.1} ms ({:.2} us per delivered event) min={:.1} ms max={:.1} ms",
            payload.len(),
            median.as_secs_f64() * 1e3,
            median.as_secs_f64() * 1e6 / delivered,
            times[0].as_secs_f64() * 1e3,
            times[ROUNDS - 1].as_secs_f64() * 1e3,
        );
    }
}

/// Mean cost of one `publish` to a channel with one `subscribe` receiver,
/// with and without the frame queue a closed SSE stream leaves behind
/// (`broadcast` encodes a frame whenever that queue exists).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "measurement; run with --release --ignored --nocapture"]
async fn publish_cost_with_an_idle_frame_queue() {
    const PUBLISHES: u32 = 20_000;
    let sse = RealtimeSse::new(RealtimeSseConfig::new());
    for (label, payload) in [("100 B", "x".repeat(100)), ("64 KiB", payload())] {
        for idle_queue in [false, true] {
            let manager = Arc::new(BroadcastManager::new());
            let mut receiver = manager.get_or_create("fan").subscribe();
            if idle_queue {
                drop(sse.channel(&manager, "fan"));
            }
            let started = Instant::now();
            for _ in 0..PUBLISHES {
                assert_eq!(manager.publish("fan", "fragment", &payload), Ok(1));
                receiver.try_recv().expect("message");
            }
            let mean = started.elapsed() / PUBLISHES;
            println!("payload={label} idle_frame_queue={idle_queue} mean={mean:?} per publish");
        }
    }
}
