//! `[security] waf_max_bodies_in_flight` through the WAF and its
//! development report.

use super::in_flight::{TEST_SERIAL, held};
use super::*;
use axum::body::Bytes;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::sync::mpsc;

/// A request whose body the WAF inspects, under `limit`.
fn request(limit: Option<usize>, content_type: &str, body: Body) -> Request {
    let mut request = Request::post("/items")
        .header(header::CONTENT_TYPE, content_type)
        .body(body)
        .unwrap();
    let security = crate::config::SecurityConfig {
        waf_max_bodies_in_flight: limit,
        ..Default::default()
    };
    request.extensions_mut().insert(security);
    request
}

/// A body that sends `first` and then whatever arrives on the returned
/// sender, ending when the sender is dropped.
fn stalled_body(first: &'static str) -> (Body, mpsc::UnboundedSender<Bytes>) {
    let (sender, receiver) = mpsc::unbounded_channel::<Bytes>();
    sender.send(Bytes::from_static(first.as_bytes())).unwrap();
    let stream = futures_util::stream::unfold(receiver, |mut receiver| async move {
        let chunk = receiver.recv().await?;
        Some((Ok::<_, std::io::Error>(chunk), receiver))
    });
    (Body::from_stream(stream), sender)
}

/// A body that records whether anything polled it.
fn watched_body() -> (Body, Arc<AtomicBool>) {
    let polled = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&polled);
    let stream = futures_util::stream::once(async move {
        flag.store(true, Ordering::Release);
        Ok::<_, std::io::Error>(Bytes::from_static(b"hello"))
    });
    (Body::from_stream(stream), polled)
}

async fn echo(request: Request) -> Response {
    let body = axum::body::to_bytes(request.into_body(), usize::MAX)
        .await
        .unwrap();
    Response::new(Body::from(body))
}

/// Runs `request` through the enforcing WAF on its own task.
fn spawn_waf(request: Request) -> tokio::task::JoinHandle<Response> {
    tokio::spawn(with_waf(request, Ruleset::V13_0, echo))
}

async fn wait_until_held(bodies: usize) {
    for _ in 0..500 {
        if held() == bodies {
            return;
        }
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    panic!("{} bodies held, expected {bodies}", held());
}

#[tokio::test]
async fn a_body_over_the_bound_is_refused_unread_until_a_place_is_given_back() {
    let _serial = TEST_SERIAL.lock().await;
    let (first, first_sender) = stalled_body("hello ");
    let (second, _second_sender) = stalled_body("hello ");
    let first = spawn_waf(request(Some(2), "text/plain", first));
    let second = spawn_waf(request(Some(2), "text/plain", second));
    wait_until_held(2).await;

    let (body, polled) = watched_body();
    let refused = with_waf(request(Some(2), "text/plain", body), Ruleset::V13_0, echo).await;
    assert_eq!(refused.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(refused.headers().get(header::RETRY_AFTER).unwrap(), "5");
    assert!(!polled.load(Ordering::Acquire), "the refused body was read");
    assert_eq!(held(), 2, "a refusal takes no place");

    // Without the setting the same request is not counted or refused.
    let unbounded = with_waf(
        request(None, "text/plain", Body::from("hello")),
        Ruleset::V13_0,
        echo,
    )
    .await;
    assert_eq!(unbounded.status(), StatusCode::OK);
    // A body the WAF does not read takes no place.
    let opaque = request(Some(2), "application/octet-stream", Body::from("hello"));
    assert_eq!(
        with_waf(opaque, Ruleset::V13_0, echo).await.status(),
        StatusCode::OK
    );
    // A refusal on the headers comes first.
    let mut encoded = request(Some(2), "text/plain", Body::from("hello"));
    encoded
        .headers_mut()
        .insert(header::CONTENT_ENCODING, HeaderValue::from_static("gzip"));
    let encoded = with_waf(encoded, Ruleset::V13_0, echo).await;
    assert_eq!(encoded.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);

    first_sender.send(Bytes::from_static(b"world")).unwrap();
    drop(first_sender);
    let first = first.await.unwrap();
    assert_eq!(first.status(), StatusCode::OK);
    let echoed = axum::body::to_bytes(first.into_body(), usize::MAX)
        .await
        .unwrap();
    assert_eq!(&echoed[..], b"hello world");
    assert_eq!(held(), 1, "a screened body gives its place back");

    let admitted = with_waf(
        request(Some(2), "text/plain", Body::from("hello")),
        Ruleset::V13_0,
        echo,
    )
    .await;
    assert_eq!(admitted.status(), StatusCode::OK);

    second.abort();
    let _ = second.await;
    assert_eq!(held(), 0, "a dropped request gives its place back");
}

#[tokio::test]
async fn a_refused_signature_gives_its_place_back() {
    let _serial = TEST_SERIAL.lock().await;
    let refused = with_waf(
        request(Some(1), "text/plain", Body::from("; cat /etc/hosts")),
        Ruleset::V13_0,
        echo,
    )
    .await;
    assert_eq!(refused.status(), StatusCode::FORBIDDEN);
    assert_eq!(held(), 0);
    let admitted = with_waf(
        request(Some(1), "text/plain", Body::from("hello")),
        Ruleset::V13_0,
        echo,
    )
    .await;
    assert_eq!(admitted.status(), StatusCode::OK);
}

#[tokio::test]
async fn the_handler_runs_after_the_place_is_given_back() {
    let _serial = TEST_SERIAL.lock().await;
    let handler = |request: Request| async move {
        assert_eq!(held(), 0, "the handler's body is still counted");
        echo(request).await
    };
    let enforced = with_waf(
        request(Some(1), "text/plain", Body::from("hello")),
        Ruleset::V13_0,
        handler,
    )
    .await;
    assert_eq!(enforced.status(), StatusCode::OK);
    let reported = with_waf_report(
        request(Some(1), "text/plain", Body::from("hello")),
        Ruleset::V13_0,
        handler,
    )
    .await;
    assert_eq!(reported.status(), StatusCode::OK);
}

#[tokio::test]
async fn the_report_passes_a_body_over_the_bound_on_unread() {
    let _serial = TEST_SERIAL.lock().await;
    let (stalled, sender) = stalled_body("hello ");
    let first = tokio::spawn(with_waf_report(
        request(Some(1), "text/plain", stalled),
        Ruleset::V13_0,
        echo,
    ));
    wait_until_held(1).await;

    let (body, polled) = watched_body();
    let handler = move |request: Request| async move {
        assert!(!polled.load(Ordering::Acquire), "the report read the body");
        echo(request).await
    };
    let passed = with_waf_report(
        request(Some(1), "text/plain", body),
        Ruleset::V13_0,
        handler,
    )
    .await;
    assert_eq!(passed.status(), StatusCode::OK);
    let echoed = axum::body::to_bytes(passed.into_body(), usize::MAX)
        .await
        .unwrap();
    assert_eq!(&echoed[..], b"hello");
    assert_eq!(held(), 1);

    drop(sender);
    assert_eq!(first.await.unwrap().status(), StatusCode::OK);
    assert_eq!(held(), 0);
}

#[test]
fn the_setting_is_read_and_checked() {
    let config: crate::config::SecurityConfig =
        toml::from_str("waf_max_bodies_in_flight = 64").unwrap();
    assert_eq!(config.waf_max_bodies_in_flight, Some(64));
    assert!(config.validate().is_ok());
    assert_eq!(
        crate::config::SecurityConfig::default().waf_max_bodies_in_flight,
        None
    );
    for (bodies, valid) in [(0, false), (1, true), (65_536, true), (65_537, false)] {
        let config = crate::config::SecurityConfig {
            waf_max_bodies_in_flight: Some(bodies),
            ..Default::default()
        };
        let result = config.validate();
        assert_eq!(result.is_ok(), valid, "{bodies}: {result:?}");
        if let Err(error) = result {
            assert!(
                error.to_string().contains("waf_max_bodies_in_flight"),
                "{error}"
            );
        }
    }
}
