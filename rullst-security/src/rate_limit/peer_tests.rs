//! Two-level peer limiter: which requests spend the IPv6 /48 budget.

use super::*;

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
            limiter.check_peer(noisy),
            request >= 120,
            "request {request}"
        );
    }
    assert_eq!(counted(&limiter.per_ipv6_48, "2001:db8:77::/48"), Some(120));
    // Its neighbours in the same /48 still have the /48 budget it did not use.
    assert!(!limiter.check_peer(ip("2001:db8:77:2::1")));
    assert_eq!(counted(&limiter.per_ipv6_48, "2001:db8:77::/48"), Some(121));
}

#[test]
fn the_48_ceiling_counts_admitted_requests_only() {
    let limiter = PeerRateLimiter::new(2, 5, Duration::from_secs(60));
    let (first, second, third) = (
        ip("2001:db8:42:1::1"),
        ip("2001:db8:42:2::1"),
        ip("2001:db8:42:3::1"),
    );
    for request in 0..10_u32 {
        assert_eq!(limiter.check_peer(first), request >= 2, "request {request}");
    }
    assert!(!limiter.check_peer(second));
    assert!(!limiter.check_peer(second));
    // The fifth admitted request of the /48 is the last one.
    assert!(!limiter.check_peer(third));
    assert_eq!(counted(&limiter.per_ipv6_48, "2001:db8:42::/48"), Some(5));
    assert!(limiter.check_peer(third));
    assert_eq!(counted(&limiter.per_ipv6_48, "2001:db8:42::/48"), Some(5));
    // A request refused at the ceiling is not counted against its /64 either.
    assert_eq!(counted(&limiter.per_peer, "2001:db8:42:3::/64"), Some(1));

    // At the ceiling, a /64 the table does not hold yet takes no slot in it.
    assert_eq!(limiter.per_peer.store.len(), 3);
    assert!(limiter.check_peer(ip("2001:db8:42:4::1")));
    assert_eq!(limiter.per_peer.store.len(), 3);
    assert_eq!(counted(&limiter.per_peer, "2001:db8:42:4::/64"), None);

    // Another /48 and IPv4 peers have their own budgets.
    assert!(!limiter.check_peer(ip("2001:db8:43:1::1")));
    assert!(!limiter.check_peer(ip("198.51.100.7")));
}

#[test]
fn ipv4_peers_are_limited_per_address_without_an_aggregate() {
    let limiter = PeerRateLimiter::new(2, 1, Duration::from_secs(60));
    let peer = ip("198.51.100.9");
    assert!(!limiter.check_peer(peer));
    assert!(!limiter.check_peer(peer));
    assert!(limiter.check_peer(peer));
    assert!(!limiter.check_peer(ip("198.51.100.10")));
    assert!(limiter.per_ipv6_48.store.is_empty());
}

#[test]
fn asking_whether_a_budget_is_used_up_counts_nothing() {
    let limiter = RateLimiter::new(2, Duration::from_secs(60));
    for _ in 0..5 {
        assert!(!limiter.is_exhausted("client"));
    }
    assert_eq!(counted(&limiter, "client"), Some(0));
    assert!(!limiter.check("client"));
    assert!(!limiter.check("client"));
    assert_eq!(counted(&limiter, "client"), Some(2));
    assert!(limiter.is_exhausted("client"));
    assert!(limiter.check("client"));
    assert_eq!(counted(&limiter, "client"), Some(2));
}

#[test]
fn a_refused_question_is_counted_as_a_block_in_telemetry() {
    let blocks = || SecurityStore::global().snapshot().rate_limit_blocks;
    let limiter = RateLimiter::new(1, Duration::from_secs(60));
    assert!(!limiter.check("peek-telemetry"));
    let before = blocks();
    assert!(limiter.is_exhausted("peek-telemetry"));
    assert!(blocks() > before);
}

#[test]
fn the_48_ceiling_ends_with_its_window() {
    let window = Duration::from_millis(60);
    let limiter = PeerRateLimiter::new(1, 1, window);
    assert!(!limiter.check_peer(ip("2001:db8:51:1::1")));
    assert!(limiter.check_peer(ip("2001:db8:51:2::1")));
    std::thread::sleep(window * 2);
    assert!(!limiter.check_peer(ip("2001:db8:51:2::1")));
}

#[test]
fn a_distributed_limiter_refuses_the_question_too() {
    let mut limiter = RateLimiter::new(10, Duration::from_secs(60));
    limiter.backend = RateLimitBackend::Distributed;
    assert!(limiter.is_exhausted("client"));
    assert!(limiter.check("client"));
}
