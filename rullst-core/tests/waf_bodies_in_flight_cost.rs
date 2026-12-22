//! What a flood of inspected request bodies costs the WAF's process in
//! memory, and what it does to other clients' requests, with and without
//! `[security] waf_max_bodies_in_flight`. Ignored by default; run each
//! attack in its own process, in release mode:
//!
//! ```text
//! cargo test -p rullst-core --release --test waf_bodies_in_flight_cost stalled -- --ignored --nocapture
//! WAF_MAX_BODIES_IN_FLIGHT=32 cargo test -p rullst-core --release --test waf_bodies_in_flight_cost stalled -- --ignored --nocapture
//! ```
//!
//! The server is `axum::serve` with the WAF and no request body deadline;
//! attackers and the victim are loopback clients in the same process.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use axum::routing::{get, post};
use axum::{Extension, Router, body::Bytes};
use rullst_core::config::SecurityConfig;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const MIB: usize = 1024 * 1024;
/// Attacking clients; the workstation this was written on has 3 GiB of
/// memory, so the count stays where an unbounded run fits in it.
const ATTACKERS: usize = 150;
const WATCH: Duration = Duration::from_secs(6);

fn limit() -> Option<usize> {
    std::env::var("WAF_MAX_BODIES_IN_FLIGHT")
        .ok()
        .map(|value| value.parse().expect("a number"))
}

async fn serve() -> SocketAddr {
    let mut security = SecurityConfig::default();
    security.waf_max_bodies_in_flight = limit();
    let app = Router::new()
        .route(
            "/items",
            post(|body: Bytes| async move { body.len().to_string() }),
        )
        .route("/health", get(|| async { "ok" }))
        .layer(axum::middleware::from_fn(
            rullst_core::security::waf_middleware,
        ))
        .layer(Extension(security));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await });
    address
}

/// The process's resident memory in MiB.
fn rss_mib() -> f64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let line = status
        .lines()
        .find(|line| line.starts_with("VmRSS:"))
        .unwrap();
    let kib: f64 = line.split_whitespace().nth(1).unwrap().parse().unwrap();
    kib / 1024.0
}

/// The slowest body shape the WAF's scan-cost test names, 1 MiB long.
fn slow_body() -> Arc<Vec<u8>> {
    let mut body = String::from("%25 /*x*/ &#65; \u{e9}");
    while body.len() < MIB {
        body.push(';');
    }
    Arc::new(body.into_bytes())
}

fn head(length: usize) -> String {
    format!(
        "POST /items HTTP/1.1\r\nhost: x\r\ncontent-type: text/plain\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n"
    )
}

/// Sends `head` then `body` and returns the response's status code (0 for
/// none) and the time until its status line.
async fn exchange(address: SocketAddr, head: &[u8], body: &[u8]) -> (u16, Duration) {
    let started = Instant::now();
    let mut stream = TcpStream::connect(address).await.unwrap();
    // A server that answers before reading the body may close the
    // connection while it is being sent.
    let _ = stream.write_all(head).await;
    let _ = stream.write_all(body).await;
    let mut response = [0_u8; 12];
    if stream.read_exact(&mut response).await.is_err() {
        return (0, started.elapsed());
    }
    let status = std::str::from_utf8(&response[9..12])
        .unwrap()
        .parse()
        .unwrap();
    (status, started.elapsed())
}

/// Another client's requests while the attack runs: a `GET` without a body
/// and a small inspected `POST`, one of each every 20 ms.
async fn victim(address: SocketAddr, done: Arc<AtomicBool>) -> Vec<(&'static str, u16, Duration)> {
    let get = b"GET /health HTTP/1.1\r\nhost: x\r\nconnection: close\r\n\r\n";
    let post = head(5);
    let mut samples = Vec::new();
    while !done.load(Ordering::Acquire) {
        let (status, took) = exchange(address, get, b"").await;
        samples.push(("GET", status, took));
        let (status, took) = exchange(address, post.as_bytes(), b"hello").await;
        samples.push(("POST", status, took));
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    samples
}

/// Samples resident memory every 10 ms until `done`; returns the largest.
async fn peak_rss(done: Arc<AtomicBool>) -> f64 {
    let mut peak = rss_mib();
    while !done.load(Ordering::Acquire) {
        peak = peak.max(rss_mib());
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    peak
}

fn report(name: &str, baseline: f64, peak: f64, end: f64, samples: &[(&str, u16, Duration)]) {
    println!(
        "{name}: waf_max_bodies_in_flight={:?} attackers={ATTACKERS} rss baseline={baseline:.0} MiB peak={peak:.0} MiB at end={end:.0} MiB",
        limit()
    );
    for method in ["GET", "POST"] {
        let mut times: Vec<Duration> = samples
            .iter()
            .filter(|(m, ..)| *m == method)
            .map(|(_, _, took)| *took)
            .collect();
        times.sort();
        let mut statuses: Vec<u16> = samples
            .iter()
            .filter(|(m, ..)| *m == method)
            .map(|(_, s, _)| *s)
            .collect();
        statuses.sort_unstable();
        statuses.dedup();
        let count = |status: u16| {
            samples
                .iter()
                .filter(|(m, s, _)| *m == method && *s == status)
                .count()
        };
        let tally: Vec<String> = statuses
            .iter()
            .map(|s| format!("{s}x{}", count(*s)))
            .collect();
        let at = |q: f64| times[((times.len() - 1) as f64 * q) as usize].as_secs_f64() * 1e3;
        println!(
            "  victim {method}: n={} statuses [{}] median={:.1} ms p99={:.1} ms max={:.1} ms",
            times.len(),
            tally.join(" "),
            at(0.5),
            at(0.99),
            at(1.0)
        );
    }
}

/// Clients that send a 1 MiB body except its last byte, then nothing.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "measurement; run with --release --ignored --nocapture"]
async fn stalled_bodies() {
    let address = serve().await;
    let baseline = rss_mib();
    let done = Arc::new(AtomicBool::new(false));
    let memory = tokio::spawn(peak_rss(Arc::clone(&done)));
    let body = slow_body();
    let mut held = Vec::with_capacity(ATTACKERS);
    for _ in 0..ATTACKERS {
        let (body, done) = (Arc::clone(&body), Arc::clone(&done));
        held.push(tokio::spawn(async move {
            let mut stream = TcpStream::connect(address).await.unwrap();
            // A refused request's connection may close before the body is sent.
            let _ = stream.write_all(head(MIB).as_bytes()).await;
            let _ = stream.write_all(&body[..MIB - 1]).await;
            while !done.load(Ordering::Acquire) {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        }));
    }
    let watching = tokio::spawn(victim(address, Arc::clone(&done)));
    tokio::time::sleep(WATCH).await;
    done.store(true, Ordering::Release);
    let samples = watching.await.unwrap();
    let peak = memory.await.unwrap();
    report("stalled", baseline, peak, rss_mib(), &samples);
    for attacker in held {
        attacker.await.unwrap();
    }
}

/// Clients that each send one complete slow-to-screen 1 MiB body at once.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "measurement; run with --release --ignored --nocapture"]
async fn complete_bodies() {
    let address = serve().await;
    let baseline = rss_mib();
    let done = Arc::new(AtomicBool::new(false));
    let memory = tokio::spawn(peak_rss(Arc::clone(&done)));
    let watching = tokio::spawn(victim(address, Arc::clone(&done)));
    let body = slow_body();
    let mut attackers = Vec::with_capacity(ATTACKERS);
    for _ in 0..ATTACKERS {
        let body = Arc::clone(&body);
        attackers.push(tokio::spawn(async move {
            exchange(address, head(MIB).as_bytes(), &body).await.0
        }));
    }
    tokio::time::sleep(WATCH).await;
    done.store(true, Ordering::Release);
    let samples = watching.await.unwrap();
    let peak = memory.await.unwrap();
    let mut statuses = Vec::new();
    for attacker in attackers {
        statuses.push(attacker.await.unwrap());
    }
    let ok = statuses.iter().filter(|s| **s == 200).count();
    let busy = statuses.iter().filter(|s| **s == 503).count();
    report("complete", baseline, peak, rss_mib(), &samples);
    println!(
        "  attackers: 200x{ok} 503x{busy} other x{}",
        statuses.len() - ok - busy
    );
}
