//! The limits on starting a generated provider sign-in, through the real
//! generated router: a browser that starts again replaces its attempt, one
//! IPv6 /48 has a share of the starts, and all clients together cannot fill
//! the challenge store. Runs in its own process: the budgets are statics.
use super::*;
use rullst::server::{Body, Request};
use std::net::{Ipv4Addr, Ipv6Addr};
use std::time::{Duration, Instant};
use tower::ServiceExt;

type App = rullst::web::axum::Router;

async fn get_from(app: &App, peer: IpAddr, uri: &str, cookies: &[&str]) -> Response {
    let mut request = Request::builder().uri(uri);
    if !cookies.is_empty() {
        request = request.header("cookie", cookies.join("; "));
    }
    let mut request = request.body(Body::empty()).unwrap();
    request
        .extensions_mut()
        .insert(ConnectInfo(SocketAddr::new(peer, 40_000)));
    app.clone().oneshot(request).await.unwrap()
}

/// Every call names another IPv4 client, so the per-client budget of the
/// routes (10 a minute) refuses nothing here.
static NEXT_CLIENT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

fn fresh_client() -> IpAddr {
    let n = NEXT_CLIENT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    IpAddr::V4(Ipv4Addr::from(0x0B00_0001 + n))
}

/// A /64 of the one IPv6 /48 this contract exhausts.
fn in_the_network(subnet: u16) -> IpAddr {
    IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0x77, subnet, 0, 0, 0, 1))
}

/// The challenge cookie a response sets and the offline provider's callback
/// it redirects to.
fn attempt_of(response: &Response) -> Option<(String, String)> {
    let cookie = response
        .headers()
        .get_all("set-cookie")
        .iter()
        .map(|value| value.to_str().unwrap().to_owned())
        .find(|cookie| cookie.starts_with("rullst_oauth_challenge="))?;
    let callback = response.headers()["location"]
        .to_str()
        .unwrap()
        .strip_prefix("http://localhost:3000")
        .unwrap();
    Some((cookie.split(';').next().unwrap().to_owned(), callback.to_owned()))
}

/// Starts a sign-in from a new client.
async fn started(app: &App, cookies: &[&str]) -> (String, String) {
    let response = get_from(app, fresh_client(), "/auth/google", cookies).await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    attempt_of(&response).unwrap()
}

/// Finishes `attempt` and returns the callback's status.
async fn finished(app: &App, attempt: &(String, String)) -> StatusCode {
    let response = get_from(app, fresh_client(), &attempt.1, &[&attempt.0]).await;
    if response.status() == StatusCode::SEE_OTHER {
        assert_eq!(response.headers()["location"], "/dashboard");
    }
    response.status()
}

async fn stored() -> u64 {
    challenges().await.unwrap().count().await.unwrap()
}

/// The most starts a budget of `per_minute` admits while `elapsed` passes:
/// its burst and what it refilled.
fn at_most(per_minute: f64, elapsed: Duration) -> u64 {
    (per_minute + elapsed.as_secs_f64() * per_minute / 60.0).ceil() as u64
}

#[tokio::test]
async fn generated_start_limits_contract() {
    let config = std::fs::read_to_string("Rullst.toml").unwrap();
    let config = rullst::config::RullstConfig::from_toml(&config).unwrap();
    assert!(rullst::config::RullstConfig::set_global(config).is_ok());
    rullst::orm::Orm::init("sqlite::memory:").await.unwrap();
    for migration in crate::migrations::get_migrations() {
        migration.up().await.unwrap();
    }
    let router = rullst::security::apply_security_baseline(
        crate::router().unwrap().into_axum(),
        rullst::config::RullstConfig::global().security.clone(),
        rullst::config::Environment::Test,
    )
    .unwrap();
    let app = &router;
    // The generated limits: 10,000 attempts of ten minutes each give all
    // clients 909 starts a minute, of which one IPv6 /48 may use 60.
    assert_eq!(MAX_LIVE_CHALLENGES, 10_000);
    assert_eq!(STARTS_PER_MINUTE, 909.0);
    assert_eq!(NETWORK_STARTS_PER_MINUTE, 60.0);

    // A browser that starts again replaces its attempt: the store still
    // holds one, and the replaced attempt cannot finish.
    let first = started(app, &[]).await;
    assert_eq!(stored().await, 1);
    let second = started(app, &[&first.0]).await;
    assert_ne!(first.0, second.0);
    assert_eq!(stored().await, 1);
    assert_eq!(finished(app, &first).await, StatusCode::BAD_REQUEST);
    assert_eq!(stored().await, 1);
    // A cookie that names no attempt deletes nothing: an unknown id, a
    // malformed value, and two cookies that differ (refused as ambiguous,
    // although one of them names this browser's attempt).
    let unknown = format!("rullst_oauth_challenge={}", "A".repeat(43));
    started(app, &[&unknown]).await;
    assert_eq!(stored().await, 2);
    started(app, &["rullst_oauth_challenge=not-an-id"]).await;
    assert_eq!(stored().await, 3);
    started(app, &[&second.0, &unknown]).await;
    assert_eq!(stored().await, 4);

    // One IPv6 /48: each /64 is another client for the per-client budget,
    // and together they have the network's share.
    let began = Instant::now();
    let mut admitted = 0;
    let mut refused = 0;
    for subnet in 0..180 {
        let response = get_from(app, in_the_network(subnet), "/auth/google", &[]).await;
        match response.status() {
            StatusCode::SEE_OTHER => admitted += 1,
            StatusCode::TOO_MANY_REQUESTS => refused += 1,
            other => panic!("unexpected status {other}"),
        }
    }
    assert!((60..=at_most(60.0, began.elapsed())).contains(&admitted), "{admitted}");
    assert!(refused > 0 && admitted + refused == 180, "{refused}");
    assert_eq!(stored().await, 4 + admitted);
    // A refused start leaves the browser its cookie and its attempt. (The
    // share refills, so a start may be admitted first: the browser then
    // holds the replacement.)
    let mut kept = started(app, &[]).await;
    let mut refusals = 0;
    for subnet in 180..190 {
        let response = get_from(app, in_the_network(subnet), "/auth/google", &[&kept.0]).await;
        if response.status() == StatusCode::TOO_MANY_REQUESTS {
            assert!(attempt_of(&response).is_none());
            refusals += 1;
            break;
        }
        kept = attempt_of(&response).unwrap();
        admitted += 1;
    }
    assert_eq!(refusals, 1);
    assert_eq!(stored().await, 4 + admitted + 1);
    // Clients of other networks are not refused with it: another /48, an
    // IPv4 client and an IPv4-mapped one, which counts as IPv4.
    for peer in [
        IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0x78, 0, 0, 0, 0, 1)),
        fresh_client(),
        IpAddr::V6(Ipv4Addr::new(12, 0, 0, 1).to_ipv6_mapped()),
    ] {
        let response = get_from(app, peer, "/auth/google", &[]).await;
        assert_eq!(response.status(), StatusCode::SEE_OTHER, "{peer}");
    }
    let before = stored().await;
    assert_eq!(before, 4 + admitted + 1 + 3);

    // More starts than the store holds, each from another client: the
    // budget of all clients answers 429 long before the store is full, so
    // none is refused with 503 and the store keeps room.
    let began = Instant::now();
    let mut admitted = 0;
    for _ in 0..=10_000 {
        let response = get_from(app, fresh_client(), "/auth/google", &[]).await;
        match response.status() {
            StatusCode::SEE_OTHER => admitted += 1,
            StatusCode::TOO_MANY_REQUESTS => {}
            other => panic!("unexpected status {other}"),
        }
    }
    let elapsed = began.elapsed();
    assert!((1..=at_most(909.0, elapsed)).contains(&admitted), "{admitted} in {elapsed:?}");
    let held = stored().await;
    assert_eq!(held, before + admitted);
    assert!(held < 10_000, "{held} after {elapsed:?}");

    // The attempts that started earlier still finish: the callback is not
    // a start. The ambiguous cookies above did not delete `second`.
    assert_eq!(finished(app, &second).await, StatusCode::SEE_OTHER);
    assert_eq!(finished(app, &kept).await, StatusCode::SEE_OTHER);
    assert_eq!(stored().await, held - 2);
    // The budget refills continuously: a moment later another client starts
    // and finishes its sign-in.
    tokio::time::sleep(Duration::from_millis(400)).await;
    let later = started(app, &[]).await;
    assert_eq!(finished(app, &later).await, StatusCode::SEE_OTHER);
}
