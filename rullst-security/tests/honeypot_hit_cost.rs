//! Measures the cost of honeypot trap hits while the telemetry store holds
//! its full 10,000 bans. Ignored by default; run it in release mode:
//!
//! ```text
//! cargo test -p rullst-security --release --test honeypot_hit_cost -- --ignored --nocapture
//! ```
#![allow(clippy::unwrap_used, clippy::expect_used)]

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use axum::{Router, routing::get};
use rullst_security::{HoneypotLayer, HoneypotState, SecurityStore};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tower::ServiceExt;

const HITS: u32 = 20_000;

fn request(peer: IpAddr, page_initiated: bool) -> Request<Body> {
    let mut builder = Request::builder().uri("/.env");
    if page_initiated {
        builder = builder.header("sec-fetch-site", "cross-site");
    }
    let mut request = builder.body(Body::empty()).unwrap();
    request
        .extensions_mut()
        .insert(ConnectInfo(SocketAddr::new(peer, 4_000)));
    request
}

async fn hits(
    app: &Router,
    threads: u32,
    peer_for: impl Fn(u32) -> (IpAddr, bool) + Send + Sync + 'static,
) -> Duration {
    let peer_for = Arc::new(peer_for);
    let started = Instant::now();
    let mut tasks = Vec::new();
    for thread in 0..threads {
        let app = app.clone();
        let peer_for = Arc::clone(&peer_for);
        tasks.push(tokio::spawn(async move {
            for hit in 0..HITS / threads {
                let (peer, page_initiated) = peer_for(thread * (HITS / threads) + hit);
                let response = app
                    .clone()
                    .oneshot(request(peer, page_initiated))
                    .await
                    .unwrap();
                assert_eq!(response.status(), StatusCode::FORBIDDEN);
            }
        }));
    }
    for task in tasks {
        task.await.unwrap();
    }
    started.elapsed()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "measurement; run with --release --ignored --nocapture"]
async fn honeypot_hit_cost() {
    let store = SecurityStore::global();
    for index in 0..10_000_u32 {
        let ip = Ipv4Addr::from(0x0a00_0000 + index);
        store.record_honeypot_trap_with_ttl(&ip.to_string(), "/.env", Duration::from_secs(3_600));
    }
    assert_eq!(store.active_banned_count(), 10_000);

    let state =
        HoneypotState::try_with_limits(vec!["/.env".into()], Duration::from_secs(900), 1_000_000)
            .unwrap();
    let app = Router::new()
        .route("/", get(|| async { "ok" }))
        .layer(HoneypotLayer::new(state));

    for threads in [1, 4] {
        let unbanned = hits(&app, threads, |_| (IpAddr::from([192, 0, 2, 1]), true)).await;
        let direct = hits(&app, threads, move |hit| {
            (
                IpAddr::from(Ipv4Addr::from(0xc612_0000 + hit + threads * 1_000_000)),
                false,
            )
        })
        .await;
        println!(
            "threads={threads} hits={HITS} page-initiated (not banned): {:.2} us/hit; direct from distinct peers (banned): {:.2} us/hit",
            unbanned.as_secs_f64() * 1e6 / f64::from(HITS),
            direct.as_secs_f64() * 1e6 / f64::from(HITS),
        );
    }
}
