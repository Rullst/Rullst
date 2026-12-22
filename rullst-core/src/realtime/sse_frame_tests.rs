//! The shared encoding writes exactly what Axum's `sse::Event` writes.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use axum::response::IntoResponse;
use axum::response::sse::{Event, Sse};
use std::convert::Infallible;

/// What Axum writes for one event.
async fn axum_bytes(event: Event) -> Bytes {
    let stream = futures_util::stream::iter([Ok::<Event, Infallible>(event)]);
    axum::body::to_bytes(Sse::new(stream).into_response().into_body(), usize::MAX)
        .await
        .unwrap()
}

async fn assert_same_as_axum(event: &str, payload: &str) {
    let ours = SseFrame::new(event, payload, MAX_PAYLOAD_BYTES).for_stream(MAX_PAYLOAD_BYTES);
    let theirs = axum_bytes(Event::default().event(event).data(payload)).await;
    assert_eq!(
        ours,
        Some(theirs.clone()),
        "event {event:?}, payload {payload:?}"
    );
    let deferred = SseFrame::deferred(event, payload).for_stream(MAX_PAYLOAD_BYTES);
    assert_eq!(
        deferred,
        Some(theirs),
        "deferred: event {event:?}, payload {payload:?}"
    );
}

#[tokio::test]
async fn events_match_axum_byte_for_byte() {
    for payload in [
        "",
        "x",
        "<p id=\"stats\">1</p>\n<p>2</p>",
        "\n",
        "\r",
        "\r\n",
        "a\r\nb",
        "trailing\n",
        "\n\nleading",
        "é ç \u{1F600}",
        " leading space",
        "data: inside",
    ] {
        assert_same_as_axum("news/item:1", payload).await;
    }
}

#[tokio::test]
async fn random_payloads_match_axum() {
    const ALPHABET: [&str; 6] = ["a", "\n", "\r", " ", "é", ":"];
    for _ in 0..500 {
        let length = rand::random_range(0..40);
        let payload: String = (0..length)
            .map(|_| ALPHABET[rand::random_range(0..ALPHABET.len())])
            .collect();
        assert_same_as_axum("tick", &payload).await;
    }
}

#[tokio::test]
async fn retry_and_keep_alive_match_axum() {
    for millis in [
        0, 1, 9, 10, 99, 100, 999, 1_000, 1_005, 2_500, 60_000, 300_000,
    ] {
        let delay = Duration::from_millis(millis);
        assert_eq!(
            encode_retry(delay),
            axum_bytes(Event::default().retry(delay)).await,
            "{millis} ms"
        );
    }
    let sub_millisecond = Duration::from_micros(1_500_900);
    assert_eq!(
        encode_retry(sub_millisecond),
        axum_bytes(Event::default().retry(sub_millisecond)).await
    );
    assert_eq!(
        Bytes::from_static(KEEP_ALIVE),
        axum_bytes(Event::default().comment("keep-alive")).await
    );
}

#[test]
fn unsendable_messages_have_no_bytes() {
    for event in [
        "",
        "line\nbreak",
        "cr\rname",
        "spaced name",
        &"e".repeat(129),
    ] {
        assert_eq!(
            SseFrame::new(event, "ok", MAX_PAYLOAD_BYTES).for_stream(MAX_PAYLOAD_BYTES),
            None
        );
        assert_eq!(
            SseFrame::deferred(event, "ok").for_stream(MAX_PAYLOAD_BYTES),
            None
        );
    }
    let largest = "x".repeat(MAX_PAYLOAD_BYTES);
    let frame = SseFrame::new("big", &largest, MAX_PAYLOAD_BYTES);
    assert_eq!(frame.payload_len(), MAX_PAYLOAD_BYTES);
    assert!(frame.for_stream(MAX_PAYLOAD_BYTES).is_some());
    assert_eq!(frame.for_stream(MAX_PAYLOAD_BYTES - 1), None);

    let too_large = SseFrame::new("big", &"x".repeat(MAX_PAYLOAD_BYTES + 1), usize::MAX);
    assert_eq!(too_large.payload_len(), MAX_PAYLOAD_BYTES + 1);
    assert_eq!(too_large.for_stream(usize::MAX), None);
}

#[test]
fn crlf_ends_two_lines_like_axum() {
    let payload = "a\r\nb\n";
    let encoded = SseFrame::new("e", payload, MAX_PAYLOAD_BYTES)
        .for_stream(MAX_PAYLOAD_BYTES)
        .unwrap();
    assert_eq!(
        &encoded[..],
        b"event: e\ndata: a\rdata: \ndata: b\ndata: \n\n"
    );
}

#[test]
fn a_frame_encoded_for_a_smaller_limit_skips_larger_payloads() {
    let at_limit = SseFrame::new("e", "12345678", 8);
    assert_eq!(
        at_limit.for_stream(8).as_deref(),
        Some(&b"event: e\ndata: 12345678\n\n"[..])
    );
    let over = SseFrame::new("e", "123456789", 8);
    assert_eq!(over.payload_len(), 9);
    assert_eq!(over.for_stream(MAX_PAYLOAD_BYTES), None);
}

#[test]
fn a_deferred_frame_is_encoded_once_for_every_stream() {
    let largest = "x".repeat(MAX_PAYLOAD_BYTES);
    let frame = SseFrame::deferred("big", &largest);
    assert_eq!(frame.payload_len(), MAX_PAYLOAD_BYTES);
    assert_eq!(frame.for_stream(MAX_PAYLOAD_BYTES - 1), None);
    let first = frame.for_stream(MAX_PAYLOAD_BYTES).unwrap();
    let second = frame.for_stream(usize::MAX).unwrap();
    assert_eq!(first.as_ptr(), second.as_ptr(), "encoded twice");
    assert!(frame.pending.lock().unwrap().is_none(), "the copy is kept");

    let too_large = SseFrame::deferred("big", &"x".repeat(MAX_PAYLOAD_BYTES + 1));
    assert_eq!(too_large.payload_len(), MAX_PAYLOAD_BYTES + 1);
    assert!(too_large.pending.lock().unwrap().is_none());
    assert_eq!(too_large.for_stream(usize::MAX), None);
}
