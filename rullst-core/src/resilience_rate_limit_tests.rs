//! Bucket retention and peer-keying tests for [`RateLimiter`].

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use axum::http::Request;
use std::net::{IpAddr, SocketAddr};

fn peer_request(ip: &str) -> axum::extract::Request {
    let mut request = Request::builder().body(axum::body::Body::empty()).unwrap();
    let address = SocketAddr::new(ip.parse::<IpAddr>().unwrap(), 443);
    request
        .extensions_mut()
        .insert(axum::extract::ConnectInfo(address));
    request
}

#[test]
fn ipv6_peers_share_one_key_per_64_prefix() {
    let first = default_key_extractor(&peer_request("2001:db8:1:2::1"));
    let rotated = default_key_extractor(&peer_request("2001:db8:1:2:ffff:ee:dd:c"));
    let other_subnet = default_key_extractor(&peer_request("2001:db8:1:3::1"));

    assert_eq!(first, "2001:db8:1:2::/64");
    assert_eq!(rotated, first);
    assert_ne!(other_subnet, first);
    assert_eq!(
        default_key_extractor(&peer_request("::ffff:192.0.2.7")),
        "192.0.2.7"
    );
    assert_eq!(
        default_key_extractor(&peer_request("192.0.2.7")),
        "192.0.2.7"
    );
}

#[test]
fn rotating_ipv6_source_addresses_cannot_bypass_the_limit() {
    let limiter = RateLimiter::new(RateLimitConfig::per_hour(2.0));
    let decisions: Vec<bool> = (1..=4)
        .map(|host| {
            let key = default_key_extractor(&peer_request(&format!("2001:db8:7:9::{host:x}")));
            limiter.check_and_consume(&key)
        })
        .collect();

    assert_eq!(decisions, [true, true, false, false]);
}

#[test]
fn distinct_keys_cannot_grow_the_bucket_map_without_bound() {
    // On a helper thread: retention that scans the whole map for every new
    // key turns this loop quadratic, which fails at the budget instead of
    // hanging the test binary.
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let limiter = RateLimiter::new(RateLimitConfig::per_hour(5.0));
        for client in 0..150_000 {
            limiter.check_and_consume(&format!("client-{client}"));
        }
        let _ = sender.send(limiter.buckets.len());
    });
    let retained = receiver
        .recv_timeout(Duration::from_secs(60))
        .expect("bounded retention keeps insertion cheap");
    assert!(retained <= 100_000, "{retained} buckets retained");
}

#[test]
fn refilled_buckets_are_released() {
    let limiter = RateLimiter::new(RateLimitConfig::per_second(1_000.0));
    for client in 0..5_000 {
        assert!(limiter.check_and_consume(&format!("burst-{client}")));
    }
    // One consumed token refills in a millisecond, after which the bucket is
    // identical to a new one.
    std::thread::sleep(Duration::from_millis(20));
    for client in 0..5_000 {
        assert!(limiter.check_and_consume(&format!("later-{client}")));
    }

    // The sweep at the 8,192nd new key runs after the pause, so every burst
    // bucket has refilled by then. Whether the newest buckets have refilled
    // too depends on how fast the second loop runs, so only the burst
    // buckets are asserted.
    assert!(
        !limiter
            .buckets
            .iter()
            .any(|bucket| bucket.key().starts_with("burst-")),
        "refilled burst buckets were retained"
    );
    assert!(
        limiter.buckets.len() <= 5_000,
        "{} buckets retained",
        limiter.buckets.len()
    );
}

#[test]
fn a_drained_bucket_is_not_reset_by_idle_sweeps() {
    let limiter = RateLimiter::new(RateLimitConfig::per_hour(2.0));
    assert!(limiter.check_and_consume("victim"));
    assert!(limiter.check_and_consume("victim"));

    for client in 0..10_000 {
        limiter.check_and_consume(&format!("client-{client}"));
    }

    assert!(!limiter.check_and_consume("victim"));
}

#[test]
fn a_full_map_evicts_the_least_recently_used_buckets() {
    let limiter = RateLimiter::new(RateLimitConfig::per_hour(1.0)).with_bucket_limit(16);
    for client in 0..16 {
        assert!(limiter.check_and_consume(&format!("client-{client}")));
    }
    std::thread::sleep(Duration::from_millis(2));
    assert!(!limiter.check_and_consume("client-15"));

    assert!(limiter.check_and_consume("newcomer"));

    assert!(limiter.buckets.len() <= 16);
    assert!(!limiter.buckets.contains_key("client-0"));
    assert!(!limiter.check_and_consume("client-15"));
    assert!(!limiter.check_and_consume("newcomer"));
}

#[test]
fn long_keys_are_stored_as_bounded_digests() {
    let limiter = RateLimiter::new(RateLimitConfig::per_hour(1.0));
    let token_a = format!("Bearer {}", "a".repeat(64 * 1024));
    let token_b = format!("Bearer {}", "b".repeat(64 * 1024));

    assert!(limiter.check_and_consume(&token_a));
    assert!(
        !limiter.check_and_consume(&token_a),
        "same key, same bucket"
    );
    assert!(
        limiter.check_and_consume(&token_b),
        "distinct keys stay distinct"
    );
    assert!(limiter.check_and_consume("short-key"));
    assert!(limiter.buckets.contains_key("short-key"));
    assert!(
        limiter
            .buckets
            .iter()
            .all(|entry| entry.key().len() <= buckets::MAX_VERBATIM_KEY_BYTES),
        "a stored key exceeded the bound"
    );

    // A verbatim key cannot impersonate another key's digest form.
    let digest_form = buckets::bounded_bucket_key(&token_a).into_owned();
    assert_ne!(
        buckets::bounded_bucket_key(&digest_form),
        digest_form.as_str()
    );
}

#[test]
fn a_full_map_is_trimmed_to_seven_eighths_before_a_new_key() {
    let limiter = RateLimiter::new(RateLimitConfig::per_hour(1.0)).with_bucket_limit(16);
    for client in 0..16 {
        assert!(limiter.check_and_consume(&format!("client-{client}")));
        // Distinct last-use instants make the eviction order exact.
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(limiter.check_and_consume("newcomer"));
    // The two least recently used buckets made room: 14 kept, then the new one.
    assert_eq!(limiter.buckets.len(), 15);
    assert!(!limiter.buckets.contains_key("client-0"));
    assert!(!limiter.buckets.contains_key("client-1"));
    assert!(limiter.buckets.contains_key("client-2"));
}

#[test]
fn refilled_buckets_are_swept_only_when_due() {
    let limiter = RateLimiter::new(RateLimitConfig::per_second(10.0)).with_bucket_limit(16);
    assert!(limiter.check_and_consume("early"));
    std::thread::sleep(Duration::from_millis(300));
    // Below capacity and before the periodic sweep, a refilled bucket stays.
    assert!(limiter.check_and_consume("later"));
    assert_eq!(limiter.buckets.len(), 2);

    // At capacity, refilled buckets go first; the rest already fit.
    let limiter = RateLimiter::new(RateLimitConfig::per_second(10.0)).with_bucket_limit(16);
    for client in 0..2 {
        assert!(limiter.check_and_consume(&format!("refilled-{client}")));
    }
    std::thread::sleep(Duration::from_millis(300));
    for client in 0..14 {
        assert!(limiter.check_and_consume(&format!("fresh-{client}")));
    }
    assert!(limiter.check_and_consume("newcomer"));
    assert_eq!(limiter.buckets.len(), 15);
    assert!(!limiter.buckets.contains_key("refilled-0"));
}

#[test]
fn has_token_peeks_without_consuming_or_creating_a_bucket() {
    // No refill: only consumption changes the bucket.
    let limiter = RateLimiter::new(RateLimitConfig::new(2.0, 0.0));
    assert!(limiter.has_token("client"));
    assert!(limiter.buckets.is_empty());

    assert!(limiter.check_and_consume("client"));
    // One token left, and peeking twice does not take it.
    assert!(limiter.has_token("client"));
    assert!(limiter.has_token("client"));
    assert!(limiter.check_and_consume("client"));
    assert!(!limiter.has_token("client"));
    assert!(!limiter.check_and_consume("client"));
    // Other keys keep their own bucket.
    assert!(limiter.has_token("other"));
}

#[test]
fn has_token_counts_the_refill_since_the_last_decision() {
    let limiter = RateLimiter::new(RateLimitConfig::new(1.0, 1_000_000_000.0));
    assert!(limiter.check_and_consume("client"));
    std::thread::sleep(std::time::Duration::from_millis(1));
    assert!(limiter.has_token("client"));
}

#[test]
fn long_bucket_keys_use_the_sha256_known_answer() {
    // FIPS 180-2 appendix B.3: one million repetitions of "a".
    let key = "a".repeat(1_000_000);
    assert_eq!(
        buckets::bounded_bucket_key(&key),
        "\0sha256:cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
    );
}

#[test]
fn retry_after_follows_the_tokens_and_the_refill_rate() {
    let wait = |tokens: f64, max_tokens: f64, refill_rate: f64| {
        super::rate_limit::seconds_until_token(
            tokens,
            &RateLimitConfig::new(max_tokens, refill_rate),
        )
    };
    for (tokens, refill_rate, seconds) in [
        (0.0, 1.0, 1),
        (0.0, 0.5, 2),
        (0.5, 0.1, 5),
        // A part of a second counts as a whole one.
        (0.0, 0.4, 3),
        (0.999, 100.0, 1),
        (0.0, 0.001, 1_000),
        (0.0, 1.0 / 60.0, 60),
        (0.0, 1.0 / 2_147_483_647.0, 2_147_483_647),
    ] {
        assert_eq!(
            wait(tokens, 1.0, refill_rate),
            Some(seconds),
            "{tokens} {refill_rate}"
        );
    }
    // Buckets that never hold a token again.
    for (max_tokens, refill_rate) in [
        (1.0, 0.0),
        (1.0, -1.0),
        (1.0, f64::NAN),
        (1.0, 1.0 / 4_294_967_296.0),
        (0.9, 1.0),
        (0.0, 0.0),
        (f64::NAN, 1.0),
    ] {
        assert_eq!(
            wait(0.0, max_tokens, refill_rate),
            None,
            "{max_tokens} {refill_rate}"
        );
    }
}

/// The `Retry-After` of the refusal of a request, if it is refused.
fn refused_after(limiter: &RateLimiter, ip: &str) -> Option<Option<String>> {
    limiter.refusal(&peer_request(ip)).map(|response| {
        assert_eq!(response.status(), axum::http::StatusCode::TOO_MANY_REQUESTS);
        response
            .headers()
            .get(axum::http::header::RETRY_AFTER)
            .map(|seconds| seconds.to_str().unwrap().to_string())
    })
}

#[test]
fn a_refusal_says_when_its_own_key_has_a_token_again() {
    let limiter = RateLimiter::new(RateLimitConfig::new(2.0, 0.05));
    let seconds = |text: &str| Some(Some(text.to_string()));
    assert_eq!(refused_after(&limiter, "192.0.2.7"), None);
    assert_eq!(refused_after(&limiter, "192.0.2.7"), None);
    assert_eq!(refused_after(&limiter, "192.0.2.7"), seconds("20"));
    // Another key's bucket is further along.
    assert_eq!(refused_after(&limiter, "192.0.2.8"), None);
    limiter.buckets.get_mut("192.0.2.8").unwrap().tokens = 0.75;
    assert_eq!(refused_after(&limiter, "192.0.2.8"), seconds("5"));

    let closed = RateLimiter::new(RateLimitConfig::new(0.0, 1.0));
    assert_eq!(refused_after(&closed, "192.0.2.7"), Some(None));
}

#[test]
fn a_client_that_waits_as_told_is_admitted() {
    let limiter = RateLimiter::new(RateLimitConfig::new(1.0, 1.25));
    assert_eq!(refused_after(&limiter, "192.0.2.7"), None);
    assert_eq!(
        refused_after(&limiter, "192.0.2.7"),
        Some(Some("1".to_string()))
    );
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(refused_after(&limiter, "192.0.2.7"), None);
}
