#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::super::blocking::{screening_permits, screens_off_worker};
use super::*;
use std::time::Duration;

/// A `GET` of `uri` with `headers`, and the security configuration that
/// `Server` installs.
fn request(uri: &str, headers: &[(header::HeaderName, String)]) -> Request {
    let mut builder = axum::http::Request::get(uri);
    for (name, value) in headers {
        builder = builder.header(name, value);
    }
    let mut req = builder.body(axum::body::Body::empty()).unwrap();
    req.extensions_mut().insert(crate::config::SecurityConfig {
        user_agent_blocklist: vec!["sqlmap".to_owned()],
        ..crate::config::SecurityConfig::default()
    });
    req
}

/// `text` after enough filler to make it `length` bytes long.
fn ending_with(text: &str, length: usize) -> String {
    let mut value = "a".repeat(length - text.len());
    value.push_str(text);
    value
}

/// Requests whose screened head is `length` bytes, each breaking one rule,
/// with the rule, and ones that break none. A URI is at most 65,534 bytes,
/// so a target of 1,000 bytes is padded with a harmless `User-Agent`.
fn cases(length: usize) -> Vec<(Request, Option<Rule>)> {
    let pad = |used: usize| "a".repeat(length - used);
    let filler = || vec![(header::USER_AGENT, pad(1000))];
    let mut cases = vec![
        (
            request(
                &format!("/?{}", ending_with("1%20union%20select%202", 998)),
                &filler(),
            ),
            Some(Rule::Query),
        ),
        (
            request(&format!("/{}/../etc", "a".repeat(992)), &filler()),
            Some(Rule::PathTraversal),
        ),
        (request(&format!("/?{}", "a".repeat(998)), &filler()), None),
    ];
    for (name, text, rule) in [
        (header::REFERER, "; cat /etc/hosts", Rule::Referer),
        (header::COOKIE, "a=1; b=1 union select 2", Rule::Cookie),
        (header::USER_AGENT, "sqlmap/1.7", Rule::UserAgent),
    ] {
        cases.push((
            request("/", &[(name.clone(), ending_with(text, length - 1))]),
            Some(rule),
        ));
        cases.push((request("/", &[(name, pad(1))]), None));
    }
    cases
}

fn bytes(req: &Request) -> usize {
    let headers = req.headers();
    screened_bytes(
        req.uri(),
        headers.get(header::USER_AGENT),
        headers.get(header::REFERER),
        headers.get_all(header::COOKIE).iter(),
    )
}

#[test]
fn the_screened_bytes_are_the_target_and_three_headers() {
    let req = request(
        "/a?b=c",
        &[
            (header::USER_AGENT, "ua".to_owned()),
            (header::REFERER, "ref".to_owned()),
            (header::COOKIE, "c=1".to_owned()),
            (header::COOKIE, "d=22".to_owned()),
            (header::ACCEPT, "x".repeat(1000)),
        ],
    );
    assert_eq!(bytes(&req), 6 + 2 + 3 + 3 + 4);
    // A second `User-Agent` or `Referer` is not screened, so not counted.
    let mut req = req;
    req.headers_mut()
        .append(header::REFERER, HeaderValue::from_static("more"));
    assert_eq!(bytes(&req), 18);
    for case in [64 * 1024, 64 * 1024 + 1] {
        for (req, _) in cases(case) {
            assert_eq!(bytes(&req), case, "{}", req.uri());
        }
    }
}

#[tokio::test]
async fn heads_on_both_sides_of_the_threshold_get_the_same_verdicts() {
    for length in [1024, 64 * 1024, 64 * 1024 + 1, 400 * 1024] {
        for (req, rule) in cases(length) {
            assert_eq!(screens_off_worker(bytes(&req)), length > 64 * 1024);
            for rules in [Ruleset::V13_0, Ruleset::V13_1] {
                assert_eq!(screen_head(&req, rules).await, rule, "{length} {rules:?}");
            }
        }
    }
}

#[test]
fn a_large_head_is_screened_in_place_outside_a_runtime() {
    let req = request(
        "/",
        &[(header::REFERER, ending_with("; cat /etc/hosts", 100_000))],
    );
    let screening = std::pin::pin!(screen_head(&req, Ruleset::V13_0));
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    assert_eq!(
        std::future::Future::poll(screening, &mut context),
        std::task::Poll::Ready(Some(Rule::Referer))
    );
}

#[tokio::test]
async fn only_a_large_head_waits_for_a_screening_permit() {
    let large = request(
        "/",
        &[(
            header::COOKIE,
            ending_with("; a=1 union select 2", 64 * 1024 + 1),
        )],
    );
    let small = request("/", &[(header::COOKIE, "a=1 union select 2".to_owned())]);
    // Every permit of the process, held briefly: a large body screened
    // meanwhile by another test waits for this one, well within its limit.
    let permits = std::sync::Arc::clone(screening_permits());
    let total = u32::try_from(super::super::blocking::permit_count()).unwrap();
    let held = permits.acquire_many_owned(total).await.unwrap();
    assert_eq!(
        screen_head(&small, Ruleset::V13_1).await,
        Some(Rule::Cookie)
    );
    let waiting = std::pin::pin!(screen_head(&large, Ruleset::V13_1));
    let mut waiting = waiting;
    assert!(
        tokio::time::timeout(Duration::from_millis(50), waiting.as_mut())
            .await
            .is_err()
    );
    drop(held);
    assert_eq!(waiting.await, Some(Rule::Cookie));
}
