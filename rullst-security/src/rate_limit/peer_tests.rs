//! Two-level peer limiter: which requests spend the IPv6 /48 budget.

use super::peer::{limit_peer, whole_seconds};
use super::*;
use axum::http::StatusCode;
use rullst_core::config::SecurityConfig;
use std::net::IpAddr;

fn ip(address: &str) -> IpAddr {
    address.parse().expect("valid IP address")
}

/// Requests counted so far in the current window of `key`.
fn counted(limiter: &RateLimiter, key: &str) -> Option<u64> {
    limiter
        .store
        .get(key)
        .map(|entry| entry.value().1.load(Ordering::Relaxed))
}

#[test]
fn a_64_refused_by_its_own_limit_does_not_spend_the_48_budget() {
    let limiter = PeerRateLimiter::default();
    let noisy = ip("2001:db8:77:1::1");
    // One /64 keeps sending after its own 120 requests are used.
    for request in 0..480_u32 {
        assert_eq!(
            limiter.check_peer(noisy).is_err(),
            request >= 120,
            "request {request}"
        );
    }
    assert_eq!(counted(&limiter.per_ipv6_48, "2001:db8:77::/48"), Some(120));
    // Its neighbours in the same /48 still have the /48 budget it did not use.
    assert!(limiter.check_peer(ip("2001:db8:77:2::1")).is_ok());
    assert_eq!(counted(&limiter.per_ipv6_48, "2001:db8:77::/48"), Some(121));
}

#[test]
fn the_48_ceiling_counts_admitted_requests_only() {
    let limiter = PeerRateLimiter::with_limits(2, 5, Duration::from_secs(60));
    let (first, second, third) = (
        ip("2001:db8:42:1::1"),
        ip("2001:db8:42:2::1"),
        ip("2001:db8:42:3::1"),
    );
    for request in 0..10_u32 {
        assert_eq!(
            limiter.check_peer(first).is_err(),
            request >= 2,
            "request {request}"
        );
    }
    assert!(limiter.check_peer(second).is_ok());
    assert!(limiter.check_peer(second).is_ok());
    // The fifth admitted request of the /48 is the last one.
    assert!(limiter.check_peer(third).is_ok());
    assert_eq!(counted(&limiter.per_ipv6_48, "2001:db8:42::/48"), Some(5));
    assert!(limiter.check_peer(third).is_err());
    assert_eq!(counted(&limiter.per_ipv6_48, "2001:db8:42::/48"), Some(5));
    // A request refused at the ceiling is not counted against its /64 either.
    assert_eq!(counted(&limiter.per_peer, "2001:db8:42:3::/64"), Some(1));

    // At the ceiling, a /64 the table does not hold yet takes no slot in it.
    assert_eq!(limiter.per_peer.store.len(), 3);
    assert!(limiter.check_peer(ip("2001:db8:42:4::1")).is_err());
    assert_eq!(limiter.per_peer.store.len(), 3);
    assert_eq!(counted(&limiter.per_peer, "2001:db8:42:4::/64"), None);

    // Another /48 and IPv4 peers have their own budgets.
    assert!(limiter.check_peer(ip("2001:db8:43:1::1")).is_ok());
    assert!(limiter.check_peer(ip("198.51.100.7")).is_ok());
}

#[test]
fn ipv4_peers_are_limited_per_address_without_an_aggregate() {
    let limiter = PeerRateLimiter::with_limits(2, 1, Duration::from_secs(60));
    let peer = ip("198.51.100.9");
    assert!(limiter.check_peer(peer).is_ok());
    assert!(limiter.check_peer(peer).is_ok());
    assert!(limiter.check_peer(peer).is_err());
    assert!(limiter.check_peer(ip("198.51.100.10")).is_ok());
    assert!(limiter.per_ipv6_48.store.is_empty());
}

#[test]
fn asking_whether_a_budget_is_used_up_counts_nothing() {
    let limiter = RateLimiter::new(2, Duration::from_secs(60));
    for _ in 0..5 {
        assert!(limiter.check_as("client", Charge::Peek).is_ok());
    }
    assert_eq!(counted(&limiter, "client"), Some(0));
    assert!(!limiter.check("client"));
    assert!(!limiter.check("client"));
    assert_eq!(counted(&limiter, "client"), Some(2));
    assert!(limiter.check_as("client", Charge::Peek).is_err());
    assert!(limiter.check("client"));
    assert_eq!(counted(&limiter, "client"), Some(2));
}

#[test]
fn a_refused_question_is_counted_as_a_block_in_telemetry() {
    let blocks = || SecurityStore::global().snapshot().rate_limit_blocks;
    let limiter = RateLimiter::new(1, Duration::from_secs(60));
    assert!(!limiter.check("peek-telemetry"));
    let before = blocks();
    assert!(limiter.check_as("peek-telemetry", Charge::Peek).is_err());
    assert!(blocks() > before);
}

#[test]
fn the_48_ceiling_ends_with_its_window() {
    let window = Duration::from_millis(60);
    let limiter = PeerRateLimiter::with_limits(1, 1, window);
    assert!(limiter.check_peer(ip("2001:db8:51:1::1")).is_ok());
    assert!(limiter.check_peer(ip("2001:db8:51:2::1")).is_err());
    std::thread::sleep(window * 2);
    assert!(limiter.check_peer(ip("2001:db8:51:2::1")).is_ok());
}

#[test]
fn a_distributed_limiter_refuses_the_question_too() {
    let mut limiter = RateLimiter::new(10, Duration::from_secs(60));
    limiter.backend = RateLimitBackend::Distributed;
    assert!(limiter.check_as("client", Charge::Peek).is_err());
    assert!(limiter.check("client"));
}

/// One distinct /64 of the /48 `2001:db8:<prefix>::/48` per index.
fn sixty_four(prefix: u16, index: u64) -> IpAddr {
    ip(&format!("2001:db8:{prefix:x}:{index:x}::1"))
}

/// How many distinct /64s of one /48 `limiter` admits before the ceiling.
fn admitted_64s(limiter: &PeerRateLimiter, prefix: u16) -> u64 {
    (0..=4_097_u64)
        .find(|index| limiter.check_peer(sixty_four(prefix, *index)).is_err())
        .unwrap_or(u64::MAX)
}

#[test]
fn the_default_ceiling_is_480_and_comes_from_the_default_settings() {
    assert_eq!(PeerRateLimiter::new().ipv6_48_per_minute(), 480);
    let from_settings = PeerRateLimiter::from_security_config(&SecurityConfig::default())
        .expect("default settings are valid");
    assert_eq!(from_settings.ipv6_48_per_minute(), 480);
    assert_eq!(admitted_64s(&from_settings, 0x60), 480);
    assert_eq!(from_settings.per_peer.max_requests, 120);
}

#[test]
fn a_configured_ceiling_replaces_480_and_keeps_the_per_client_limit() {
    for ceiling in [120_u64, 240, 4_096] {
        let limiter = PeerRateLimiter::new()
            .try_with_ipv6_48_per_minute(ceiling)
            .expect("ceiling in range");
        assert_eq!(limiter.ipv6_48_per_minute(), ceiling);
        assert_eq!(admitted_64s(&limiter, 0x61), ceiling, "{ceiling}");
        assert_eq!(limiter.per_peer.max_requests, 120);
        // Another /48 has a budget of its own.
        assert!(limiter.check_peer(sixty_four(0x62, 0)).is_ok());
    }
    let mut settings = SecurityConfig::default();
    settings.rate_limit_ipv6_48_per_minute = 240;
    let limiter = PeerRateLimiter::from_security_config(&settings).expect("valid setting");
    assert_eq!(admitted_64s(&limiter, 0x63), 240);
}

#[test]
fn a_ceiling_below_the_per_client_limit_or_above_4096_is_refused() {
    for ceiling in [0_u64, 1, 119, 4_097, u64::MAX] {
        let error = PeerRateLimiter::new()
            .try_with_ipv6_48_per_minute(ceiling)
            .expect_err("out of range");
        assert_eq!(error, RateLimitError::Ipv6PrefixCeilingOutOfRange(ceiling));
        assert_eq!(
            error.to_string(),
            format!(
                "rate_limit_ipv6_48_per_minute = {ceiling} must be between 120 (the per-client limit) and 4096"
            )
        );
        let mut settings = SecurityConfig::default();
        settings.rate_limit_ipv6_48_per_minute = ceiling;
        assert_eq!(
            PeerRateLimiter::from_security_config(&settings).map(|_| ()),
            Err(RateLimitError::Ipv6PrefixCeilingOutOfRange(ceiling))
        );
    }
}

#[test]
fn core_startup_validation_and_the_limiter_accept_the_same_ceilings() {
    for ceiling in [0_u64, 119, 120, 121, 480, 4_095, 4_096, 4_097, u64::MAX] {
        let mut settings = SecurityConfig::default();
        settings.rate_limit_ipv6_48_per_minute = ceiling;
        assert_eq!(
            settings.validate().is_ok(),
            PeerRateLimiter::from_security_config(&settings).is_ok(),
            "{ceiling}"
        );
    }
}

#[tokio::test]
async fn the_explicit_middleware_applies_its_limiter_and_fails_closed_without_one() {
    use axum::{Router, body::Body, extract::ConnectInfo, middleware, routing::get};
    use tower::ServiceExt;

    let request = |peer: IpAddr| {
        let mut request = axum::http::Request::get("/")
            .body(Body::empty())
            .expect("valid request");
        request
            .extensions_mut()
            .insert(ConnectInfo(std::net::SocketAddr::new(peer, 443)));
        request
    };
    let limiter = PeerRateLimiter::new()
        .try_with_ipv6_48_per_minute(120)
        .expect("ceiling in range");
    let app = Router::new()
        .route("/", get(|| async { StatusCode::OK }))
        .layer(middleware::from_fn(move |req, next| {
            peer_rate_limit_middleware(limiter.clone(), req, next)
        }));
    for index in 0..120 {
        let response = app.clone().oneshot(request(sixty_four(0x64, index))).await;
        assert_eq!(response.expect("response").status(), StatusCode::OK);
    }
    let refused = app.oneshot(request(sixty_four(0x64, 120))).await;
    assert_eq!(
        refused.expect("response").status(),
        StatusCode::TOO_MANY_REQUESTS
    );

    let unconfigured = Router::new()
        .route("/", get(|| async { StatusCode::OK }))
        .layer(middleware::from_fn(|req, next| limit_peer(None, req, next)));
    let response = unconfigured
        .oneshot(request(ip("198.51.100.20")))
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
}

/// The `Retry-After` seconds of `ip`'s refusal, `Ok` when it is admitted.
fn retry_after(limiter: &PeerRateLimiter, address: &str) -> Result<(), Option<Duration>> {
    limiter
        .check_peer(ip(address))
        .map_err(|refused| refused.retry_after)
}

/// Makes the window of `key` one that started `ago` earlier.
fn age(limiter: &RateLimiter, key: &str, ago: Duration) {
    limiter.store.get_mut(key).expect("a tracked key").0 -= ago;
}

/// `left` is `expected`, less the moment the test itself took.
fn assert_left(left: Result<(), Option<Duration>>, expected: u64) {
    let left = left.expect_err("refused").expect("a known end");
    let expected = Duration::from_secs(expected);
    assert!(
        left <= expected && left > expected - Duration::from_secs(5),
        "{left:?} is not {expected:?}"
    );
}

#[test]
fn a_refusal_knows_when_the_window_that_refused_it_ends() {
    let limiter = PeerRateLimiter::with_limits(1, 2, Duration::from_secs(60));
    // An IPv4 address, and an IPv6 client at its own limit.
    for (address, key) in [
        ("198.51.100.9", "198.51.100.9"),
        ("2001:db8:7:1::1", "2001:db8:7:1::/64"),
    ] {
        assert!(limiter.check_peer(ip(address)).is_ok());
        assert_left(retry_after(&limiter, address), 60);
        age(&limiter.per_peer, key, Duration::from_secs(20));
        assert_left(retry_after(&limiter, address), 40);
    }

    // The /48 at its ceiling: a new client waits for the /48 window.
    assert!(limiter.check_peer(ip("2001:db8:7:2::1")).is_ok());
    age(
        &limiter.per_ipv6_48,
        "2001:db8:7::/48",
        Duration::from_secs(30),
    );
    assert_left(retry_after(&limiter, "2001:db8:7:3::1"), 30);
    // The first client's own window ends after it, in 40 seconds.
    assert_left(retry_after(&limiter, "2001:db8:7:1::1"), 40);
    // One whose own window has ended waits for the /48 only.
    age(
        &limiter.per_peer,
        "2001:db8:7:2::/64",
        Duration::from_secs(60),
    );
    assert_left(retry_after(&limiter, "2001:db8:7:2::1"), 30);
    // Asking counted nothing and tracked no new client.
    assert_eq!(counted(&limiter.per_peer, "2001:db8:7:1::/64"), Some(1));
    assert_eq!(counted(&limiter.per_peer, "2001:db8:7:3::/64"), None);
}

/// A client below its own limit is not told to wait for its own window.
#[test]
fn an_unused_budget_does_not_lengthen_the_wait() {
    let limiter = PeerRateLimiter::with_limits(2, 1, Duration::from_secs(60));
    assert!(limiter.check_peer(ip("2001:db8:8:1::1")).is_ok());
    age(
        &limiter.per_ipv6_48,
        "2001:db8:8::/48",
        Duration::from_secs(50),
    );
    assert_left(retry_after(&limiter, "2001:db8:8:1::1"), 10);
}

#[test]
fn refusals_without_a_known_end_say_none() {
    // No budget at all, and a table full of other clients.
    let closed = PeerRateLimiter::with_limits(0, 1, Duration::from_secs(60));
    assert_eq!(retry_after(&closed, "198.51.100.9"), Err(None));
    let full = PeerRateLimiter::with_limits(1, 1, Duration::from_secs(60));
    for index in 0..MAX_RATE_LIMIT_IDENTITIES {
        full.per_peer
            .store
            .insert(index.to_string(), (Instant::now(), AtomicU64::new(1)));
    }
    assert_eq!(retry_after(&full, "198.51.100.9"), Err(None));
    let mut distributed = RateLimiter::new(1, Duration::from_secs(60));
    distributed.backend = RateLimitBackend::Distributed;
    assert_eq!(
        distributed.check_as("client", Charge::Count),
        Err(Refused { retry_after: None })
    );
}

/// `Retry-After` of the `429` that `limiter` answers `198.51.100.9` with.
async fn header_of(limiter: &PeerRateLimiter) -> Option<String> {
    use tower::ServiceExt;
    let limiter = limiter.clone();
    let app = axum::Router::new()
        .route("/", axum::routing::get(|| async { "ok" }))
        .layer(axum::middleware::from_fn(move |request, next| {
            peer_rate_limit_middleware(limiter.clone(), request, next)
        }));
    let mut request = axum::http::Request::get("/")
        .body(axum::body::Body::empty())
        .expect("a request");
    request
        .extensions_mut()
        .insert(axum::extract::ConnectInfo(std::net::SocketAddr::new(
            ip("198.51.100.9"),
            4_000,
        )));
    let response = app.oneshot(request).await.expect("a response");
    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    response
        .headers()
        .get(axum::http::header::RETRY_AFTER)
        .map(|value| value.to_str().expect("text").to_string())
}

#[tokio::test]
async fn the_429_carries_the_seconds_rounded_up() {
    let limiter = PeerRateLimiter::with_limits(1, 1, Duration::from_secs(60));
    assert!(limiter.check_peer(ip("198.51.100.9")).is_ok());
    assert_eq!(header_of(&limiter).await.as_deref(), Some("60"));
    age(
        &limiter.per_peer,
        "198.51.100.9",
        Duration::from_millis(30_500),
    );
    assert_eq!(header_of(&limiter).await.as_deref(), Some("30"));
    age(
        &limiter.per_peer,
        "198.51.100.9",
        Duration::from_millis(29_000),
    );
    assert_eq!(header_of(&limiter).await.as_deref(), Some("1"));
    let closed = PeerRateLimiter::with_limits(0, 1, Duration::from_secs(60));
    assert_eq!(header_of(&closed).await, None);
}

#[test]
fn a_part_of_a_second_counts_as_a_whole_one() {
    for (milliseconds, seconds) in [(0, 1), (1, 1), (1_000, 1), (1_001, 2), (60_000, 60)] {
        assert_eq!(whole_seconds(Duration::from_millis(milliseconds)), seconds);
    }
}
