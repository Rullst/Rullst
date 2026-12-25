//! What request bodies under inspection cost a production `Server` in
//! memory, and how many of another client's inspected requests succeed,
//! with and without `[security] waf_max_body_bytes_in_flight`. Ignored by
//! default; run one attack per process, in release mode:
//!
//! ```text
//! cargo test -p rullst-core --release --lib waf_bytes_cost::one_byte -- --ignored --nocapture
//! WAF_BYTES=67108864 cargo test -p rullst-core --release --lib waf_bytes_cost::one_byte -- --ignored --nocapture
//! ```
//!
//! `BODY_TIMEOUT` sets `request_body_timeout` in seconds (default 30).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::loopback_tests::start;
use super::*;
use crate::config::{BehaviorVersion, Environment, SecurityConfig, ServerConfig};
use axum::body::Bytes;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const MIB: usize = 1024 * 1024;
const WATCH: Duration = Duration::from_secs(8);

fn bound() -> Option<u64> {
    std::env::var("WAF_BYTES")
        .ok()
        .map(|value| value.parse().unwrap())
}

fn body_timeout() -> Duration {
    Duration::from_secs(std::env::var("BODY_TIMEOUT").map_or(30, |value| value.parse().unwrap()))
}

async fn serve() -> SocketAddr {
    // The route skips the CSRF token, so the WAF decides.
    let security = SecurityConfig {
        waf_max_body_bytes_in_flight: bound(),
        csrf_signed_webhook_paths: vec!["/items".into()],
        ..SecurityConfig::default()
    };
    security.validate().unwrap();
    let router = crate::Router::new()
        .route(
            "/items",
            axum::routing::post(|body: Bytes| async move { body.len().to_string() }),
        )
        .route("/", axum::routing::get(|| async { "ok" }));
    let mut server = Server::new(router).request_body_timeout(body_timeout());
    server.limits = server.limits.resolve(&ServerConfig::default()).unwrap();
    let limits = server.limits;
    let app = server
        .into_static_app_with_behavior(security, Environment::Production, BehaviorVersion::V13_1)
        .unwrap();
    let running = start(app, limits).await;
    let address = running.address;
    // The server runs until the test process ends.
    std::mem::forget(running);
    address
}

fn rss_mib() -> f64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    status
        .lines()
        .find(|line| line.starts_with("VmRSS:"))
        .and_then(|line| line.split_whitespace().nth(1)?.parse::<f64>().ok())
        .map_or(0.0, |kib| kib / 1024.0)
}

fn head(length: usize) -> String {
    format!(
        "POST /items HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n"
    )
}

/// The status of the response to `head` and `body` on a new connection
/// (0 when the server closes without one).
async fn exchange(address: SocketAddr, head: &[u8], body: &[u8]) -> u16 {
    let Ok(mut stream) = TcpStream::connect(address).await else {
        return 0;
    };
    let _ = stream.write_all(head).await;
    let _ = stream.write_all(body).await;
    let mut response = [0_u8; 12];
    match tokio::time::timeout(Duration::from_secs(30), stream.read_exact(&mut response)).await {
        Ok(Ok(_)) => std::str::from_utf8(&response[9..12])
            .ok()
            .and_then(|status| status.parse().ok())
            .unwrap_or(0),
        _ => 0,
    }
}

/// One honest small JSON `POST` and one `GET` every 45 ms until `done`.
async fn honest(address: SocketAddr, done: Arc<AtomicBool>) -> (Vec<u16>, Vec<u16>) {
    let body = br#"{"note":"hello"}"#;
    let post = head(body.len());
    let get = b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n";
    let (mut posts, mut gets) = (Vec::new(), Vec::new());
    while !done.load(Ordering::Acquire) {
        posts.push(exchange(address, post.as_bytes(), body).await);
        gets.push(exchange(address, get, b"").await);
        tokio::time::sleep(Duration::from_millis(45)).await;
    }
    (posts, gets)
}

async fn peak_rss(done: Arc<AtomicBool>) -> f64 {
    let mut peak = rss_mib();
    while !done.load(Ordering::Acquire) {
        peak = peak.max(rss_mib());
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    peak
}

fn tally(statuses: &[u16]) -> String {
    let mut kinds: Vec<u16> = statuses.to_vec();
    kinds.sort_unstable();
    kinds.dedup();
    kinds
        .iter()
        .map(|kind| format!("{kind}x{}", statuses.iter().filter(|s| *s == kind).count()))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Runs `attackers` copies of `attack` for [`WATCH`] while an honest client
/// posts, and prints peak memory and the honest client's results.
async fn measure<F, Fut>(name: &str, attackers: usize, attack: F)
where
    F: Fn(SocketAddr, Arc<AtomicBool>, Arc<AtomicUsize>) -> Fut,
    Fut: std::future::Future<Output = ()> + Send + 'static,
{
    let address = serve().await;
    let baseline = rss_mib();
    let done = Arc::new(AtomicBool::new(false));
    let sent = Arc::new(AtomicUsize::new(0));
    let memory = tokio::spawn(peak_rss(Arc::clone(&done)));
    let mut tasks = Vec::with_capacity(attackers);
    for _ in 0..attackers {
        tasks.push(tokio::spawn(attack(
            address,
            Arc::clone(&done),
            Arc::clone(&sent),
        )));
    }
    let watching = tokio::spawn(honest(address, Arc::clone(&done)));
    tokio::time::sleep(WATCH).await;
    done.store(true, Ordering::Release);
    let (posts, gets) = watching.await.unwrap();
    let peak = memory.await.unwrap();
    for task in tasks {
        task.abort();
    }
    let ok = posts.iter().filter(|status| **status == 200).count();
    println!(
        "{name}: bound={:?} body_timeout={:?} attackers={attackers} attacker bytes sent={} rss baseline={baseline:.0} MiB peak={peak:.0} MiB; honest POST {ok}/{} ok [{}], GET [{}]",
        bound(),
        body_timeout(),
        sent.load(Ordering::Relaxed),
        posts.len(),
        tally(&posts),
        tally(&gets),
    );
}

/// Connections that each send a request head declaring 1 MiB and one body
/// byte, then wait, reconnecting when the server closes them.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "measurement; run with --release --ignored --nocapture"]
async fn one_byte() {
    let attackers = std::env::var("ATTACKERS").map_or(200, |value| value.parse().unwrap());
    measure("one byte", attackers, |address, done, sent| async move {
        let request = format!("{}{{", head(MIB));
        while !done.load(Ordering::Acquire) {
            let Ok(mut stream) = TcpStream::connect(address).await else {
                continue;
            };
            if stream.write_all(request.as_bytes()).await.is_err() {
                continue;
            }
            sent.fetch_add(request.len(), Ordering::Relaxed);
            let mut buffer = [0_u8; 256];
            // Until the server answers or closes.
            let _ = stream.read(&mut buffer).await;
        }
    })
    .await;
}

/// Connections that each send a 1 MiB body except its last byte, then
/// wait, sending it again when the server closes them.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "measurement; run with --release --ignored --nocapture"]
async fn mebibyte_stalled() {
    let body: Arc<Vec<u8>> = Arc::new(benign(MIB));
    measure("1 MiB stalled", 150, move |address, done, sent| {
        let body = Arc::clone(&body);
        async move {
            while !done.load(Ordering::Acquire) {
                let Ok(mut stream) = TcpStream::connect(address).await else {
                    continue;
                };
                let _ = stream.write_all(head(MIB).as_bytes()).await;
                if stream.write_all(&body[..MIB - 1]).await.is_ok() {
                    sent.fetch_add(MIB - 1, Ordering::Relaxed);
                }
                let mut buffer = [0_u8; 256];
                let _ = stream.read(&mut buffer).await;
            }
        }
    })
    .await;
}

/// Connections that each send whole 1 MiB bodies that are slow to screen,
/// one after another.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "measurement; run with --release --ignored --nocapture"]
async fn slow_to_screen() {
    let mut text = String::from("[\"%25 /*x*/ &#65; \u{e9}");
    while text.len() < MIB - 2 {
        text.push(';');
    }
    text.push_str("\"]");
    let body: Arc<Vec<u8>> = Arc::new(text.into_bytes());
    measure("slow to screen", 150, move |address, done, sent| {
        let body = Arc::clone(&body);
        async move {
            while !done.load(Ordering::Acquire) {
                let start = Instant::now();
                let status = exchange(address, head(body.len()).as_bytes(), &body).await;
                if status != 0 {
                    sent.fetch_add(body.len(), Ordering::Relaxed);
                }
                if start.elapsed() < Duration::from_millis(10) {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            }
        }
    })
    .await;
}

/// 400 connections that each send 1,999 of a 2,000-byte body and wait:
/// in one write, or (`FRAMES=bytes`) one byte per write. Prints how much
/// resident memory the held bodies add.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "measurement; run with --release --ignored --nocapture"]
async fn tiny_frames() {
    const CLIENTS: usize = 400;
    const LENGTH: usize = 2_000;
    let one_byte_writes = std::env::var("FRAMES").is_ok_and(|frames| frames == "bytes");
    let address = serve().await;
    let body = benign(LENGTH);
    let baseline = rss_mib();
    let done = Arc::new(AtomicBool::new(false));
    let mut clients = Vec::with_capacity(CLIENTS);
    for _ in 0..CLIENTS {
        let (body, done) = (body.clone(), Arc::clone(&done));
        clients.push(tokio::spawn(async move {
            let mut stream = TcpStream::connect(address).await.unwrap();
            stream.set_nodelay(true).unwrap();
            stream.write_all(head(LENGTH).as_bytes()).await.unwrap();
            if one_byte_writes {
                for byte in &body[..LENGTH - 1] {
                    stream.write_all(std::slice::from_ref(byte)).await.unwrap();
                    tokio::task::yield_now().await;
                }
            } else {
                stream.write_all(&body[..LENGTH - 1]).await.unwrap();
            }
            while !done.load(Ordering::Acquire) {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        }));
    }
    // Every byte sent, then time for the server to read them.
    tokio::time::sleep(Duration::from_secs(10)).await;
    let held = rss_mib();
    done.store(true, Ordering::Release);
    for client in clients {
        client.abort();
    }
    println!(
        "tiny frames: bound={:?} one_byte_writes={one_byte_writes} clients={CLIENTS} body bytes held={} rss baseline={baseline:.1} MiB held={held:.1} MiB (+{:.1} MiB)",
        bound(),
        CLIENTS * (LENGTH - 1),
        held - baseline,
    );
}

/// A JSON body of `length` bytes the WAF accepts.
fn benign(length: usize) -> Vec<u8> {
    let mut body = b"{\"note\":\"".to_vec();
    while body.len() + 2 < length {
        body.extend_from_slice(b"lorem ipsum ");
    }
    body.truncate(length - 2);
    body.extend_from_slice(b"\"}");
    body
}
