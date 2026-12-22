//! The credential limit of the generated SaaS starter, through the real
//! generated router and the security baseline: each client (an IPv4 address
//! or an IPv6 /64) has its budget, the /64s of one IPv6 /48 share theirs, a
//! client over its own budget spends nothing of its network's share, and
//! IPv4 clients (also IPv4-mapped ones) have no network share. Runs in its
//! own process: the budgets are statics.
use super::*;
use rullst::server::Body;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::time::{Duration, Instant};
use tower::ServiceExt;

const CSRF: &str = "CredentialLimitsContractCsrf0001";

type App = rullst::web::axum::Router;

/// A `POST /login` without a password from `peer`: the limit takes it, and
/// the form extractor refuses it (`422`) before any password work.
async fn submit(app: &App, peer: IpAddr) -> Response {
    let request = Request::builder()
        .method("POST")
        .uri("/login")
        .header("host", "localhost:3000")
        .header("cookie", format!("rullst_csrf={CSRF}"))
        .header("x-csrf-token", CSRF)
        .header("content-type", "application/x-www-form-urlencoded")
        .extension(rullst::extract::ConnectInfo(SocketAddr::new(peer, 40_000)))
        .body(Body::from(format!("_token={CSRF}&email=member%40example.test")))
        .unwrap();
    app.clone().oneshot(request).await.unwrap()
}

/// Whether the limit let the submission through; a refusal is the
/// framework's `429`.
async fn admitted(app: &App, peer: IpAddr) -> bool {
    let response = submit(app, peer).await;
    match response.status() {
        StatusCode::UNPROCESSABLE_ENTITY => true,
        StatusCode::TOO_MANY_REQUESTS => {
            let body = rullst::web::axum::body::to_bytes(response.into_body(), 1 << 16).await.unwrap();
            assert_eq!(&body[..], b"Rate limit exceeded. Please try again later.");
            false
        }
        other => panic!("unexpected status {other} from {peer}"),
    }
}

async fn count_admitted(app: &App, peers: impl IntoIterator<Item = IpAddr>) -> u64 {
    let mut count = 0;
    for peer in peers {
        count += u64::from(admitted(app, peer).await);
    }
    count
}

/// The most a budget of `per_minute` admits within `elapsed`: its burst and
/// what refilled meanwhile.
fn at_most(per_minute: f64, elapsed: Duration) -> u64 {
    (per_minute + elapsed.as_secs_f64() * per_minute / 60.0).ceil() as u64
}

/// The /64 `subnet` of the IPv6 /48 `network`.
fn in_network(network: u16, subnet: u16) -> IpAddr {
    IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, network, subnet, 0, 0, 0, 1))
}

#[tokio::test]
async fn generated_credential_limits_contract() {
    assert_eq!(CREDENTIAL_ATTEMPTS_PER_MINUTE, 10.0);
    assert_eq!(NETWORK_CREDENTIAL_ATTEMPTS_PER_MINUTE, 120.0);
    rullst::orm::Orm::init("sqlite::memory:").await.unwrap();
    for migration in crate::migrations::get_migrations() {
        migration.up().await.unwrap();
    }
    // `Server` adds CSRF and the secure headers to the router; so does this.
    let router = rullst::security::apply_security_baseline(
        crate::router().unwrap().into_axum(),
        rullst::config::RullstConfig::global().security.clone(),
        rullst::config::Environment::Test,
    )
    .unwrap();
    let app = &router;

    // One IPv4 client: its own budget, then the framework's 429.
    let began = Instant::now();
    let client = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1));
    let passed = count_admitted(app, (0..30).map(|_| client)).await;
    assert!((10..=at_most(10.0, began.elapsed())).contains(&passed), "{passed}");
    // The addresses of one IPv6 /64 are one client.
    let began = Instant::now();
    let passed = count_admitted(
        app,
        (1..=30).map(|host| IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 1, 1, 0, 0, 0, host))),
    )
    .await;
    assert!((10..=at_most(10.0, began.elapsed())).contains(&passed), "{passed}");

    // One IPv6 /48: each /64 is another client, and together they have the
    // network's share.
    let began = Instant::now();
    let passed = count_admitted(app, (0..300).map(|subnet| in_network(2, subnet))).await;
    assert!((120..=at_most(120.0, began.elapsed())).contains(&passed), "{passed}");
    // Clients of other networks are not refused with it (another /48), and
    // IPv4 and IPv4-mapped clients have no share: more of them than the
    // share are each admitted.
    assert!(admitted(app, in_network(4, 0)).await);
    let ipv4 = (0..150).map(|n| IpAddr::V4(Ipv4Addr::new(198, 51, 100, n)));
    assert_eq!(count_admitted(app, ipv4).await, 150);
    let mapped = (0..150).map(|n| IpAddr::V6(Ipv4Addr::new(203, 0, 113, n).to_ipv6_mapped()));
    assert_eq!(count_admitted(app, mapped).await, 150);

    // A client over its own budget spends nothing of its network's share:
    // after one /64 sent 40, the other /64s of its /48 still have all but
    // the 10 it was admitted.
    let began = Instant::now();
    let passed = count_admitted(app, (0..40).map(|_| in_network(3, 0))).await;
    assert!((10..=at_most(10.0, began.elapsed())).contains(&passed), "{passed}");
    let others = count_admitted(app, (1..=200).map(|subnet| in_network(3, subnet))).await;
    let total = passed + others;
    assert!(others >= 110, "{others}");
    assert!(total <= at_most(120.0, began.elapsed()), "{total}");

    // The share refills continuously: a moment later the network admits
    // another client.
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert!(admitted(app, in_network(2, 2_000)).await);
}
