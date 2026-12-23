//! Bans cover an IPv6 peer's /64 and an IPv4 peer's address in any form.

use super::*;
use axum::{Router, routing::get};
use tower::ServiceExt;

fn request(path: &str, peer: &str) -> Request<Body> {
    let mut request = Request::builder()
        .uri(path)
        .body(Body::empty())
        .expect("valid request");
    request.extensions_mut().insert(ConnectInfo(
        peer.parse::<SocketAddr>().expect("valid socket address"),
    ));
    request
}

async fn status(app: &Router, path: &str, peer: &str) -> StatusCode {
    app.clone()
        .oneshot(request(path, peer))
        .await
        .expect("response")
        .status()
}

fn app(state: &HoneypotState) -> Router {
    Router::new()
        .route("/", get(|| async { StatusCode::OK }))
        .layer(HoneypotLayer::new(state.clone()))
}

#[tokio::test]
async fn a_trap_hit_bans_the_whole_ipv6_64() {
    let state = HoneypotState::new(vec!["/.env".to_string()]);
    let app = app(&state);

    assert_eq!(
        status(&app, "/.env", "[2001:db8:1:2::1]:5000").await,
        StatusCode::FORBIDDEN
    );
    // Another address of the same /64 is refused too.
    assert_eq!(
        status(&app, "/", "[2001:db8:1:2:ffff:ffff:ffff:ffff]:5000").await,
        StatusCode::FORBIDDEN
    );
    assert!(state.is_banned("2001:db8:1:2::2"));
    // One ban for the /64, not one per address.
    assert_eq!(state.banned_count(), 1);

    // The neighbouring /64 is not.
    assert_eq!(
        status(&app, "/", "[2001:db8:1:3::1]:5000").await,
        StatusCode::OK
    );
    assert!(!state.is_banned("2001:db8:1:3::1"));
}

#[tokio::test]
async fn rotating_inside_a_64_cannot_evict_other_bans() {
    let state =
        HoneypotState::try_with_limits(vec!["/.env".to_string()], Duration::from_secs(60), 2)
            .expect("valid honeypot state");
    let app = app(&state);
    assert_eq!(
        status(&app, "/.env", "192.0.2.10:5000").await,
        StatusCode::FORBIDDEN
    );
    // Direct hits from many addresses of one /64: the first is banned, the
    // rest are refused before reaching the trap.
    for host in 1..=8 {
        let peer = format!("[2001:db8:9:9::{host:x}]:5000");
        assert_eq!(status(&app, "/.env", &peer).await, StatusCode::FORBIDDEN);
    }
    assert_eq!(state.banned_count(), 2);
    assert_eq!(
        status(&app, "/", "192.0.2.10:5000").await,
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn an_ipv4_mapped_peer_shares_the_ipv4_ban() {
    let state = HoneypotState::new(vec!["/.env".to_string()]);
    let app = app(&state);

    assert_eq!(
        status(&app, "/.env", "192.0.2.10:5000").await,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        status(&app, "/", "[::ffff:192.0.2.10]:5000").await,
        StatusCode::FORBIDDEN
    );
    assert!(state.is_banned("::ffff:192.0.2.10"));

    state.ban_ip("::ffff:198.51.100.7".to_string());
    assert!(state.is_banned("198.51.100.7"));
    assert_eq!(
        status(&app, "/", "198.51.100.7:5000").await,
        StatusCode::FORBIDDEN
    );
    // IPv4 neighbours stay separate.
    assert_eq!(status(&app, "/", "198.51.100.8:5000").await, StatusCode::OK);
}

#[test]
fn ban_keys_keep_ipv4_and_mask_ipv6_to_64_bits() {
    let key = |ip: &str| ban_key(ip.parse().expect("address")).to_string();
    assert_eq!(key("192.0.2.1"), "192.0.2.1");
    assert_eq!(key("::ffff:192.0.2.1"), "192.0.2.1");
    assert_eq!(key("2001:db8:a:b:c:d:e:f"), "2001:db8:a:b::");
    assert_eq!(key("2001:db8:a:b::"), "2001:db8:a:b::");
    assert_eq!(key("::1"), "::");
    assert_eq!(key("fe80::1:2:3:4"), "fe80::");
    // Translated IPv4 clients keep one key each.
    assert_eq!(key("64:ff9b::192.0.2.10"), "192.0.2.10");
    assert_eq!(key("64:ff9b::198.51.100.7"), "198.51.100.7");
    assert_eq!(key("::ffff:0:192.0.2.1"), "192.0.2.1");
    // Only the well-known /96 forms: other prefixes are /64s.
    assert_eq!(key("64:ff9b:1::192.0.2.10"), "64:ff9b:1::");
    assert_eq!(key("64:ff9b:0:0:1::"), "64:ff9b::");
    assert_eq!(key("::ffff:1:192.0.2.1"), "::");
}

#[tokio::test]
async fn translated_ipv4_clients_are_banned_one_by_one() {
    let state = HoneypotState::new(vec!["/.env".to_string()]);
    let app = app(&state);
    assert_eq!(
        status(&app, "/.env", "[64:ff9b::c000:20a]:5000").await,
        StatusCode::FORBIDDEN
    );
    assert!(state.is_banned("192.0.2.10"));
    assert_eq!(
        status(&app, "/", "[64:ff9b::c000:20b]:5000").await,
        StatusCode::OK
    );
}

#[test]
fn ban_ranges_name_the_ipv4_address_or_the_64() {
    let range = |ip: &str| ban_range(ip.parse().expect("address"));
    assert_eq!(range("192.0.2.1"), "192.0.2.1");
    assert_eq!(range("64:ff9b::192.0.2.1"), "192.0.2.1");
    assert_eq!(range("2001:db8:a:b:c:d:e:f"), "2001:db8:a:b::/64");
}

/// The telemetry record of a ban names the range the layer refuses; Core
/// computes it on its own, so this keeps the two in step.
#[tokio::test]
async fn the_telemetry_record_names_the_range_the_ban_covers() {
    let state = HoneypotState::new(vec!["/.env".to_string()]);
    let app = app(&state);
    for (socket, peer) in [
        ("[2001:db8:77:1::9]:5000", "2001:db8:77:1::9"),
        ("[64:ff9b::c633:6477]:5000", "64:ff9b::c633:6477"),
        ("198.51.100.78:5000", "198.51.100.78"),
    ] {
        assert_eq!(status(&app, "/.env", socket).await, StatusCode::FORBIDDEN);
        let record = crate::telemetry::SecurityStore::global()
            .active_bans()
            .into_iter()
            .find(|record| record.ip == peer)
            .expect("a telemetry ban record");
        let expected = ban_range(peer.parse().expect("address"));
        assert!(
            record
                .reason
                .ends_with(&format!("; the ban covers {expected}")),
            "{peer}: {}",
            record.reason
        );
    }
}

#[tokio::test]
async fn lifting_a_ban_admits_the_whole_64_and_clears_its_records() {
    let telemetry = crate::telemetry::SecurityStore::global();
    let state = HoneypotState::new(vec!["/.env".to_string()]);
    let app = app(&state);
    for peer in ["[2001:db8:78:1::1]:5000", "[2001:db8:78:2::1]:5000"] {
        assert_eq!(status(&app, "/.env", peer).await, StatusCode::FORBIDDEN);
        assert_eq!(status(&app, "/", peer).await, StatusCode::FORBIDDEN);
    }

    // Any address of the /64 names the ban.
    assert!(state.unban_ip("2001:db8:78:1::ffff"));
    let first = "[2001:db8:78:1::1]:5000";
    assert_eq!(status(&app, "/", first).await, StatusCode::OK);
    assert!(!telemetry.is_banned("2001:db8:78:1::1"));
    // The other /64 stays banned in both places.
    let second = "[2001:db8:78:2::1]:5000";
    assert_eq!(status(&app, "/", second).await, StatusCode::FORBIDDEN);
    assert!(telemetry.is_banned("2001:db8:78:2::1"));

    assert!(!state.unban_ip("2001:db8:78:1::1"));
    assert!(!state.unban_ip("not an address"));
    // A later trap hit bans the peer again.
    status(&app, "/.env", first).await;
    assert_eq!(status(&app, "/", first).await, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn a_ban_of_another_state_keeps_its_record() {
    let telemetry = crate::telemetry::SecurityStore::global();
    let state = || HoneypotState::new(vec!["/.env".to_string()]);
    let (first, second) = (state(), state());
    let peer = "198.18.77.5";
    for state in [&first, &second] {
        status(&app(state), "/.env", "198.18.77.5:5000").await;
    }
    assert!(!state().unban_ip(peer));
    assert!(telemetry.is_banned(peer));

    assert!(first.unban_ip(peer));
    assert!(second.is_banned(peer));
    assert!(telemetry.is_banned(peer));

    assert!(second.unban_ip(peer));
    assert!(!telemetry.is_banned(peer));
    for invalid in ["198.18.77.0/24", "", "*", "::/0", "198.18.77.5:5000"] {
        assert!(!second.unban_ip(invalid), "{invalid}");
    }
}
