#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;

fn wall_clock_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock after the epoch")
        .as_secs()
}

fn ban_record(ip: &str, expires_at_unix_secs: u64) -> BannedIpRecord {
    BannedIpRecord {
        ip: ip.to_string(),
        reason: "test".to_string(),
        timestamp_str: current_timestamp_str(),
        expires_at_unix_secs,
    }
}

fn event_types(store: &SecurityStore) -> Vec<String> {
    store
        .live_events
        .lock()
        .expect("telemetry lock")
        .iter()
        .map(|event| event.event_type.clone())
        .collect()
}

#[test]
fn counter_helpers_increment_only_their_own_snapshot_field() {
    let store = SecurityStore::new();
    let helpers: [fn(&SecurityStore); 12] = [
        SecurityStore::inc_zero_trust_mismatches,
        SecurityStore::inc_schema_violations,
        SecurityStore::inc_sri_signed_assets,
        SecurityStore::inc_mfa_verifications,
        SecurityStore::inc_deception_hits,
        SecurityStore::inc_cswsh_blocks,
        SecurityStore::inc_rate_limit_blocks,
        SecurityStore::inc_siem_dispatches,
        SecurityStore::inc_login_jail_bans,
        SecurityStore::inc_secure_headers,
        SecurityStore::inc_idor_warnings,
        SecurityStore::inc_timing_guard_protected,
    ];
    for (index, helper) in helpers.iter().enumerate() {
        for _ in 0..=index {
            helper(&store);
        }
    }

    let snapshot = store.snapshot();
    assert_eq!(
        [
            snapshot.zero_trust_mismatches,
            snapshot.schema_violations,
            snapshot.sri_signed_assets,
            snapshot.mfa_verifications,
            snapshot.deception_hits,
            snapshot.cswsh_blocks,
            snapshot.rate_limit_blocks,
            snapshot.siem_dispatches,
            snapshot.login_jail_bans,
            snapshot.secure_headers_applied,
            snapshot.idor_warnings,
            snapshot.timing_guard_protected,
        ],
        [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]
    );
    assert_eq!(snapshot.sanitizations, 0);
    assert_eq!(snapshot.rbac_denials, 0);
}

#[test]
fn recorders_count_and_publish_their_events() {
    let store = SecurityStore::new();
    store.record_sanitization("script tag removed");
    store.record_rbac_denial("alice", "/admin/users");
    store.record_pii_masked(3);
    store.record_pii_masked(2);

    let snapshot = store.snapshot();
    assert_eq!(snapshot.sanitizations, 1);
    assert_eq!(snapshot.rbac_denials, 1);
    assert_eq!(store.pii_masked_count.load(Ordering::Relaxed), 5);

    let events = store.live_events.lock().expect("telemetry lock");
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].event_type, "RBAC_ACCESS_DENIED");
    assert!(events[0].details.contains("alice"));
    assert!(events[0].details.contains("/admin/users"));
    assert_eq!(events[1].event_type, "XSS_PAYLOAD_NEUTRALIZED");
    assert_eq!(events[1].details, "script tag removed");
}

#[test]
fn honeypot_trap_bans_the_peer_for_fifteen_minutes_of_wall_clock_time() {
    let store = SecurityStore::new();
    let before = wall_clock_secs();
    store.record_honeypot_trap("192.0.2.7", "/.env");
    let after = wall_clock_secs();

    assert_eq!(store.active_banned_count(), 1);
    let record = store.banned_ips.get("192.0.2.7").expect("active ban");
    assert!(record.expires_at_unix_secs >= before + 15 * 60);
    assert!(record.expires_at_unix_secs <= after + 15 * 60);
    assert!(record.reason.contains("/.env"));
    drop(record);

    assert_eq!(store.snapshot().honeypot_traps, 1);
    let hits = store.honeypot_route_hits.get("/.env").expect("route hits");
    assert_eq!(hits.load(Ordering::Relaxed), 1);
    drop(hits);
    assert_eq!(event_types(&store), ["HONEYPOT_TRAP_TRIGGERED"]);
}

#[test]
fn ban_table_stops_growing_at_its_cap_but_refreshes_known_peers() {
    let store = SecurityStore::new();
    for index in 0..MAX_TELEMETRY_BANS {
        let ip = format!("10.0.{}.{}", index / 256, index % 256);
        store
            .banned_ips
            .insert(ip.clone(), ban_record(&ip, u64::MAX));
    }

    store.record_honeypot_trap("192.0.2.200", "/wp-admin");
    assert_eq!(store.banned_ips.len(), MAX_TELEMETRY_BANS);
    assert!(!store.banned_ips.contains_key("192.0.2.200"));

    store.record_honeypot_trap("10.0.0.5", "/wp-admin");
    assert_eq!(store.banned_ips.len(), MAX_TELEMETRY_BANS);
    let refreshed = store.banned_ips.get("10.0.0.5").expect("known peer");
    assert!(refreshed.reason.contains("/wp-admin"));
    assert_ne!(refreshed.expires_at_unix_secs, u64::MAX);
}

#[test]
fn route_hit_table_stops_growing_at_its_cap_but_counts_known_routes() {
    let store = SecurityStore::new();
    for index in 0..MAX_HONEYPOT_ROUTES {
        store
            .honeypot_route_hits
            .insert(format!("/trap/{index}"), AtomicU64::new(0));
    }

    store.record_honeypot_observation("192.0.2.9", "/trap/new");
    assert_eq!(store.honeypot_route_hits.len(), MAX_HONEYPOT_ROUTES);
    assert!(!store.honeypot_route_hits.contains_key("/trap/new"));

    store.record_honeypot_observation("192.0.2.9", "/trap/7");
    let hits = store
        .honeypot_route_hits
        .get("/trap/7")
        .expect("known route");
    assert_eq!(hits.load(Ordering::Relaxed), 1);
}

#[test]
fn pruning_drops_bans_that_expire_at_or_before_now() {
    let store = SecurityStore::new();
    let now = 1_000_000;
    store
        .banned_ips
        .insert("192.0.2.1".into(), ban_record("192.0.2.1", now - 1));
    store
        .banned_ips
        .insert("192.0.2.2".into(), ban_record("192.0.2.2", now));
    store
        .banned_ips
        .insert("192.0.2.3".into(), ban_record("192.0.2.3", now + 1));

    store.prune_expired_bans_at(now);

    let mut remaining = store
        .banned_ips
        .iter()
        .map(|entry| entry.key().clone())
        .collect::<Vec<_>>();
    remaining.sort();
    assert_eq!(remaining, ["192.0.2.3"]);
}

#[test]
fn wall_clock_pruning_drops_bans_from_the_past() {
    let store = SecurityStore::new();
    store
        .banned_ips
        .insert("192.0.2.1".into(), ban_record("192.0.2.1", 1_000));
    store
        .banned_ips
        .insert("192.0.2.2".into(), ban_record("192.0.2.2", u64::MAX));

    store.prune_expired_bans();
    assert!(!store.banned_ips.contains_key("192.0.2.1"));
    assert!(store.banned_ips.contains_key("192.0.2.2"));

    store
        .banned_ips
        .insert("192.0.2.3".into(), ban_record("192.0.2.3", 1_000));
    assert_eq!(store.active_banned_count(), 1);
}

#[test]
fn live_event_buffer_keeps_the_newest_fifty_events() {
    let store = SecurityStore::new();
    for index in 0..=MAX_LIVE_EVENTS {
        store.push_local_event(LiveSecurityEvent::local(
            "TEST",
            format!("event {index}"),
            "unknown",
        ));
    }

    let events = store.live_events.lock().expect("telemetry lock");
    assert_eq!(events.len(), MAX_LIVE_EVENTS);
    assert_eq!(events[0].details, format!("event {MAX_LIVE_EVENTS}"));
    assert_eq!(events[MAX_LIVE_EVENTS - 1].details, "event 1");
}

#[test]
fn a_flood_of_one_type_does_not_push_out_the_others() {
    let store = SecurityStore::new();
    let push = |event_type: &str, details: &str| {
        store.push_local_event(LiveSecurityEvent::local(event_type, details, "unknown"));
    };
    push("LOGIN_JAIL_TRIGGERED", "first");
    push("HONEYPOT", "trap");
    push("LOGIN_JAIL_TRIGGERED", "second");
    for index in 0..500 {
        push("XSS", &format!("flood {index}"));
    }
    push("RBAC", "after");

    let events = store.live_events();
    assert_eq!(events.len(), MAX_LIVE_EVENTS);
    let details: Vec<&str> = events.iter().map(|event| event.details.as_str()).collect();
    assert_eq!(details[..2], ["after", "flood 499"]);
    assert_eq!(details[46..], ["flood 454", "second", "trap", "first"]);
    assert_eq!(store.live_events_total(), 504);
}

#[test]
fn one_address_does_not_push_out_events_of_the_same_type_from_others() {
    let store = SecurityStore::new();
    let push = |details: &str, client: &str| {
        store.push_local_event(LiveSecurityEvent::local("HONEYPOT", details, client));
    };
    push("first", "192.0.2.1");
    push("second", "192.0.2.2");
    for index in 0..500 {
        push(&format!("flood {index}"), "192.0.2.99");
    }
    let details: Vec<String> = store
        .live_events()
        .into_iter()
        .map(|event| event.details)
        .collect();
    assert_eq!(details.len(), MAX_LIVE_EVENTS);
    assert_eq!(details[0], "flood 499");
    assert_eq!(details[47..], ["flood 452", "second", "first"]);
}

/// The type is judged before the address, so changing addresses does not help
/// a flood against the other types.
#[test]
fn a_flood_of_one_type_from_many_addresses_does_not_push_out_the_others() {
    let store = SecurityStore::new();
    store.push_local_event(LiveSecurityEvent::local("RBAC", "kept", "192.0.2.1"));
    for index in 0..500 {
        store.push_local_event(LiveSecurityEvent::local(
            "XSS",
            "flood",
            format!("2001:db8::{index:x}"),
        ));
    }
    let events = store.live_events();
    assert_eq!(events.len(), MAX_LIVE_EVENTS);
    assert_eq!(events[MAX_LIVE_EVENTS - 1].details, "kept");
}

/// A property that a feed keeping the newest events has too, not a regression
/// test.
#[test]
fn among_equally_frequent_types_the_oldest_event_leaves() {
    let store = SecurityStore::new();
    for index in 0..=MAX_LIVE_EVENTS {
        store.push_local_event(LiveSecurityEvent::local(
            format!("TYPE_{index}"),
            "one of its type",
            "unknown",
        ));
    }
    let events = store.live_events();
    assert_eq!(events.len(), MAX_LIVE_EVENTS);
    assert_eq!(events[0].event_type, format!("TYPE_{MAX_LIVE_EVENTS}"));
    assert_eq!(events[MAX_LIVE_EVENTS - 1].event_type, "TYPE_1");
}

#[test]
fn accessors_return_sorted_copies_of_the_active_collections() {
    let store = SecurityStore::new();
    store.record_honeypot_trap("192.0.2.9", "/wp-login.php");
    store.record_honeypot_trap("192.0.2.3", "/.env");
    store.record_honeypot_trap("192.0.2.9", "/.env");
    store.record_honeypot_observation("192.0.2.5", "/.git/config");
    store.banned_ips.insert(
        "192.0.2.1".to_string(),
        ban_record("192.0.2.1", wall_clock_secs().saturating_sub(1)),
    );

    let bans = store.active_bans();
    let ips: Vec<&str> = bans.iter().map(|ban| ban.ip.as_str()).collect();
    assert_eq!(ips, ["192.0.2.3", "192.0.2.9"]);
    assert!(store.is_banned("192.0.2.9"));
    assert!(store.is_banned("192.0.2.3"));
    assert!(!store.is_banned("192.0.2.5"), "an observation is not a ban");
    assert!(!store.is_banned("192.0.2.1"), "the ban has expired");
    assert!(!store.is_banned("not an address"));

    assert_eq!(
        store.honeypot_route_hits(),
        [
            ("/.env".to_string(), 2),
            ("/.git/config".to_string(), 1),
            ("/wp-login.php".to_string(), 1),
        ]
    );

    let events = store.live_events();
    assert_eq!(events.len(), 4);
    assert_eq!(events[0].client_ip, "192.0.2.5", "newest first");
    assert_eq!(events, store.live_events(), "reading does not drain");
}

#[test]
fn an_expired_ban_stays_out_of_is_banned_before_it_is_pruned() {
    let store = SecurityStore::new();
    store.banned_ips.insert(
        "192.0.2.44".to_string(),
        ban_record("192.0.2.44", wall_clock_secs()),
    );
    assert!(!store.is_banned("192.0.2.44"));
    store.banned_ips.insert(
        "192.0.2.44".to_string(),
        ban_record("192.0.2.44", wall_clock_secs() + 60),
    );
    assert!(store.is_banned("192.0.2.44"));
}

#[test]
fn trap_hits_sweep_expired_bans_at_most_once_per_second() {
    let store = SecurityStore::new();
    let now = 1_000_000;
    store
        .banned_ips
        .insert("192.0.2.1".to_string(), ban_record("192.0.2.1", now - 1));
    store.prune_expired_bans_once_per_second(now);
    assert!(
        store.banned_ips.is_empty(),
        "the first hit of a second sweeps"
    );

    store
        .banned_ips
        .insert("192.0.2.2".to_string(), ban_record("192.0.2.2", now - 1));
    store.prune_expired_bans_once_per_second(now);
    assert_eq!(
        store.banned_ips.len(),
        1,
        "a later hit of that second does not"
    );
    assert!(
        !store.is_banned("192.0.2.2"),
        "readers still see it expired"
    );

    store.prune_expired_bans_once_per_second(now + 1);
    assert!(store.banned_ips.is_empty(), "the next second sweeps again");
    // A clock that steps back sweeps too.
    store
        .banned_ips
        .insert("192.0.2.3".to_string(), ban_record("192.0.2.3", 1));
    store.prune_expired_bans_once_per_second(now - 10);
    assert!(store.banned_ips.is_empty());
}

#[test]
fn a_full_table_of_expired_bans_makes_room_for_the_next_trap_hit() {
    let store = SecurityStore::new();
    for index in 0..MAX_TELEMETRY_BANS {
        let ip = format!("10.0.{}.{}", index / 256, index % 256);
        store.banned_ips.insert(ip.clone(), ban_record(&ip, 1));
    }
    store.record_honeypot_trap("192.0.2.200", "/wp-admin");
    assert!(store.is_banned("192.0.2.200"));
    assert_eq!(store.banned_ips.len(), 1);
}

#[test]
fn forgetting_a_ban_removes_every_record_it_covers_and_no_other() {
    let store = SecurityStore::new();
    let ttl = Duration::from_secs(60);
    for ip in [
        "2001:db8:1:2::1",
        "2001:db8:1:2::2",
        "2001:db8:1:3::1",
        "192.0.2.1",
    ] {
        store.record_honeypot_trap_with_ttl(ip, "/.env", ttl);
    }
    assert_eq!(store.forget_ban("2001:db8:1:2::ffff"), 2);
    assert_eq!(store.forget_ban("2001:db8:1:2::ffff"), 0);
    assert_eq!(store.forget_ban("unknown"), 0);
    assert_eq!(store.forget_ban("::ffff:192.0.2.1"), 1);
    let left: Vec<String> = store.active_bans().into_iter().map(|ban| ban.ip).collect();
    assert_eq!(left, ["2001:db8:1:3::1"]);
}
