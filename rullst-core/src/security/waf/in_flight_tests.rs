//! `[security] waf_max_body_bytes_in_flight` through the WAF and its
//! development report.

use super::in_flight::{TEST_SERIAL, held};
use super::*;
use axum::body::Bytes;
use std::time::Duration;
use tokio::sync::mpsc;

/// A request whose body the WAF inspects, under a bound of `limit` bytes.
fn request(limit: Option<u64>, content_type: &str, body: Body) -> Request {
    let mut request = Request::post("/items")
        .header(header::CONTENT_TYPE, content_type)
        .body(body)
        .unwrap();
    let security = crate::config::SecurityConfig {
        waf_max_body_bytes_in_flight: limit,
        ..Default::default()
    };
    request.extensions_mut().insert(security);
    request
}

/// A body that sends `first` and then whatever arrives on the returned
/// sender, ending when the sender is dropped.
fn stalled_body(first: Vec<u8>) -> (Body, mpsc::UnboundedSender<Bytes>) {
    let (sender, receiver) = mpsc::unbounded_channel::<Bytes>();
    sender.send(Bytes::from(first)).unwrap();
    let stream = futures_util::stream::unfold(receiver, |mut receiver| async move {
        let chunk = receiver.recv().await?;
        Some((Ok::<_, std::io::Error>(chunk), receiver))
    });
    (Body::from_stream(stream), sender)
}

/// `length` bytes the WAF accepts, in two frames.
fn two_frames(length: usize) -> Body {
    let half = Bytes::from(vec![b'a'; length / 2]);
    let rest = Bytes::from(vec![b'b'; length - length / 2]);
    Body::from_stream(futures_util::stream::iter([
        Ok::<_, std::io::Error>(half),
        Ok(rest),
    ]))
}

async fn echo(request: Request) -> Response {
    let body = axum::body::to_bytes(request.into_body(), usize::MAX)
        .await
        .unwrap();
    Response::new(Body::from(body))
}

async fn echoed(response: Response) -> Bytes {
    axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap()
}

async fn enforce(request: Request) -> Response {
    with_waf(request, Ruleset::V13_0, echo).await
}

async fn wait_until_held(bytes: usize) {
    for _ in 0..500 {
        if held() == bytes {
            return;
        }
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    panic!("{} bytes held, expected {bytes}", held());
}

#[tokio::test]
async fn bodies_that_sent_little_take_little_of_the_bound() {
    let _serial = TEST_SERIAL.lock().await;
    let mut stalled = Vec::new();
    for _ in 0..100 {
        let (body, sender) = stalled_body(b"a".to_vec());
        let task = tokio::spawn(enforce(request(Some(1_000), "text/plain", body)));
        stalled.push((task, sender));
    }
    wait_until_held(100).await;
    let admitted = enforce(request(Some(1_000), "text/plain", two_frames(900))).await;
    assert_eq!(admitted.status(), StatusCode::OK);
    assert_eq!(echoed(admitted).await.len(), 900);
    assert_eq!(held(), 100);
    for (task, sender) in stalled {
        drop(sender);
        assert_eq!(task.await.unwrap().status(), StatusCode::OK);
    }
    assert_eq!(held(), 0);
}

#[tokio::test]
async fn a_body_whose_bytes_do_not_fit_is_refused_until_bytes_are_given_back() {
    let _serial = TEST_SERIAL.lock().await;
    let (stalled, sender) = stalled_body(vec![b'a'; 600]);
    let first = tokio::spawn(enforce(request(Some(1_000), "text/plain", stalled)));
    wait_until_held(600).await;

    // Its first frame fits, its second does not.
    let refused = enforce(request(Some(1_000), "text/plain", two_frames(500))).await;
    assert_eq!(refused.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(refused.headers().get(header::RETRY_AFTER).unwrap(), "5");
    assert_eq!(held(), 600, "a refused body gives its bytes back");
    // Exactly the room left fits.
    let exact = enforce(request(Some(1_000), "text/plain", two_frames(400))).await;
    assert_eq!(exact.status(), StatusCode::OK);

    // Without the setting nothing is counted or refused.
    let unbounded = enforce(request(None, "text/plain", two_frames(500))).await;
    assert_eq!(unbounded.status(), StatusCode::OK);
    assert_eq!(echoed(unbounded).await.len(), 500);
    // A body the WAF does not read is not counted.
    let opaque = request(Some(1_000), "application/octet-stream", two_frames(500));
    assert_eq!(enforce(opaque).await.status(), StatusCode::OK);
    // A refusal on the headers comes first.
    let mut encoded = request(Some(1_000), "text/plain", two_frames(500));
    encoded
        .headers_mut()
        .insert(header::CONTENT_ENCODING, HeaderValue::from_static("gzip"));
    assert_eq!(
        enforce(encoded).await.status(),
        StatusCode::UNSUPPORTED_MEDIA_TYPE
    );
    assert_eq!(held(), 600);

    sender.send(Bytes::from_static(b"bb")).unwrap();
    drop(sender);
    let first = first.await.unwrap();
    assert_eq!(first.status(), StatusCode::OK);
    assert_eq!(echoed(first).await.len(), 602);
    assert_eq!(held(), 0, "a screened body gives its bytes back");

    let admitted = enforce(request(Some(1_000), "text/plain", two_frames(500))).await;
    assert_eq!(admitted.status(), StatusCode::OK);
}

#[tokio::test]
async fn a_dropped_or_refused_request_gives_its_bytes_back() {
    let _serial = TEST_SERIAL.lock().await;
    let (stalled, _sender) = stalled_body(vec![b'a'; 300]);
    let task = tokio::spawn(enforce(request(Some(1_000), "text/plain", stalled)));
    wait_until_held(300).await;
    task.abort();
    let _ = task.await;
    assert_eq!(held(), 0);

    let refused = enforce(request(
        Some(1_000),
        "text/plain",
        Body::from("; cat /etc/hosts"),
    ))
    .await;
    assert_eq!(refused.status(), StatusCode::FORBIDDEN);
    assert_eq!(held(), 0);
}

#[tokio::test]
async fn the_handler_runs_after_the_bytes_are_given_back() {
    let _serial = TEST_SERIAL.lock().await;
    let handler = |request: Request| async move {
        assert_eq!(held(), 0, "the handler's body is still counted");
        echo(request).await
    };
    let enforced = with_waf(
        request(Some(1_000), "text/plain", Body::from("hello")),
        Ruleset::V13_0,
        handler,
    )
    .await;
    assert_eq!(enforced.status(), StatusCode::OK);
    let reported = with_waf_report(
        request(Some(1_000), "text/plain", Body::from("hello")),
        Ruleset::V13_0,
        handler,
    )
    .await;
    assert_eq!(reported.status(), StatusCode::OK);
}

#[tokio::test]
async fn the_report_passes_a_body_over_the_bound_on_whole() {
    let _serial = TEST_SERIAL.lock().await;
    let (stalled, sender) = stalled_body(vec![b'a'; 600]);
    let first = tokio::spawn(with_waf_report(
        request(Some(1_000), "text/plain", stalled),
        Ruleset::V13_0,
        echo,
    ));
    wait_until_held(600).await;

    let handler = |request: Request| async move {
        assert_eq!(held(), 600, "the passed body is still counted");
        echo(request).await
    };
    let passed = with_waf_report(
        request(Some(1_000), "text/plain", two_frames(500)),
        Ruleset::V13_0,
        handler,
    )
    .await;
    assert_eq!(passed.status(), StatusCode::OK);
    let body = echoed(passed).await;
    assert_eq!(body.len(), 500);
    assert_eq!(&body[..250], &[b'a'; 250][..]);
    assert_eq!(&body[250..], &[b'b'; 250][..]);
    assert_eq!(held(), 600);

    drop(sender);
    assert_eq!(first.await.unwrap().status(), StatusCode::OK);
    assert_eq!(held(), 0);
}

#[test]
fn the_setting_is_read_and_checked() {
    let config: crate::config::SecurityConfig =
        toml::from_str("waf_max_body_bytes_in_flight = 268435456").unwrap();
    assert_eq!(config.waf_max_body_bytes_in_flight, Some(268_435_456));
    assert!(config.validate().is_ok());
    assert_eq!(
        crate::config::SecurityConfig::default().waf_max_body_bytes_in_flight,
        None
    );
    for (bytes, valid) in [
        (0, false),
        ((1 << 20) - 1, false),
        (1 << 20, true),
        (1 << 40, true),
        ((1 << 40) + 1, false),
    ] {
        let config = crate::config::SecurityConfig {
            waf_max_body_bytes_in_flight: Some(bytes),
            ..Default::default()
        };
        let result = config.validate();
        assert_eq!(result.is_ok(), valid, "{bytes}: {result:?}");
        if let Err(error) = result {
            assert!(
                error.to_string().contains("waf_max_body_bytes_in_flight"),
                "{error}"
            );
        }
    }
}
