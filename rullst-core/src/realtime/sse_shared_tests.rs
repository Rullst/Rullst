//! Streams of one channel share each message's encoded frame.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use crate::realtime::Channel;
use axum::body::Body;
use std::time::Duration;

type Chunks = futures_util::stream::BoxStream<'static, Result<axum::body::Bytes, axum::Error>>;

async fn next_chunk(body: &mut Chunks) -> Option<axum::body::Bytes> {
    tokio::time::timeout(Duration::from_secs(5), body.next())
        .await
        .expect("the stream answers in time")
        .map(|chunk| chunk.expect("chunk"))
}

/// The body of an admitted stream, after its leading `retry:` field.
async fn admitted(response: Response) -> Chunks {
    let mut body = Body::new(response.into_body()).into_data_stream().boxed();
    assert_eq!(
        next_chunk(&mut body).await.as_deref(),
        Some(&b"retry: 1000\n\n"[..])
    );
    body
}

#[tokio::test]
async fn streams_of_one_channel_send_the_same_bytes() {
    let manager = BroadcastManager::new();
    let sse = RealtimeSse::new(RealtimeSseConfig::new());
    let mut first = admitted(sse.channel(&manager, "fan")).await;
    let mut second = admitted(sse.channel(&manager, "fan")).await;

    assert_eq!(manager.publish("fan", "tick", "a\nb"), Ok(2));
    let one = next_chunk(&mut first).await.unwrap();
    let other = next_chunk(&mut second).await.unwrap();
    assert_eq!(&one[..], b"event: tick\ndata: a\ndata: b\n\n");
    // One encoding, shared: both streams hold the same buffer.
    assert_eq!(one.as_ptr(), other.as_ptr());
}

#[tokio::test]
async fn subscribers_and_streams_of_a_channel_all_receive() {
    let manager = BroadcastManager::new();
    let sse = RealtimeSse::new(RealtimeSseConfig::new());
    let mut receiver = manager.get_or_create("mixed").subscribe();
    let mut stream = admitted(sse.channel(&manager, "mixed")).await;
    let mut passed_in = admitted(sse.subscribe(manager.get_or_create("mixed").subscribe())).await;

    assert_eq!(manager.publish("mixed", "tick", "1"), Ok(3));
    let message = receiver.recv().await.unwrap();
    assert_eq!(
        (
            message.channel.as_str(),
            message.event.as_str(),
            message.payload.as_str()
        ),
        ("mixed", "tick", "1")
    );
    let expected = Some(&b"event: tick\ndata: 1\n\n"[..]);
    assert_eq!(next_chunk(&mut stream).await.as_deref(), expected);
    assert_eq!(next_chunk(&mut passed_in).await.as_deref(), expected);

    // Only the shared streams left.
    drop(receiver);
    drop(passed_in);
    assert_eq!(manager.publish("mixed", "tick", "2"), Ok(1));
    assert_eq!(
        next_chunk(&mut stream).await.as_deref(),
        Some(&b"event: tick\ndata: 2\n\n"[..])
    );
}

#[tokio::test]
async fn a_channel_with_only_streams_is_kept_until_they_end() {
    let manager = BroadcastManager::new();
    let sse = RealtimeSse::new(RealtimeSseConfig::new());
    let stream = admitted(sse.channel(&manager, "watched")).await;
    // Sweeps keep a channel a stream still reads.
    manager.remove_idle_channels();
    assert_eq!(manager.channels.len(), 1);
    assert_eq!(manager.publish("watched", "tick", "1"), Ok(1));

    drop(stream);
    assert!(manager.publish("watched", "tick", "2").is_err());
    assert_eq!(manager.channels.len(), 0);
}

#[tokio::test]
async fn an_event_postpones_the_keep_alive() {
    let manager = BroadcastManager::new();
    let sse = RealtimeSse::new(RealtimeSseConfig::new().with_keep_alive(Duration::from_secs(1)));
    let mut body = admitted(sse.channel(&manager, "quiet")).await;
    tokio::time::sleep(Duration::from_millis(600)).await;
    manager.publish("quiet", "tick", "1").unwrap();
    let event_at = tokio::time::Instant::now();
    assert_eq!(
        next_chunk(&mut body).await.as_deref(),
        Some(&b"event: tick\ndata: 1\n\n"[..])
    );
    assert_eq!(
        next_chunk(&mut body).await.as_deref(),
        Some(KEEP_ALIVE_BYTES)
    );
    // A full interval after the event, not after the stream opened.
    assert!(
        event_at.elapsed() >= Duration::from_millis(900),
        "{:?}",
        event_at.elapsed()
    );
}

#[tokio::test]
async fn the_first_keep_alive_waits_a_full_interval() {
    let manager = BroadcastManager::new();
    let sse = RealtimeSse::new(RealtimeSseConfig::new().with_keep_alive(Duration::from_secs(1)));
    let mut body = admitted(sse.channel(&manager, "quiet")).await;
    let early = tokio::time::timeout(Duration::from_millis(700), body.next()).await;
    assert!(
        early.is_err(),
        "nothing is sent before the interval: {early:?}"
    );
    assert_eq!(
        next_chunk(&mut body).await.as_deref(),
        Some(KEEP_ALIVE_BYTES)
    );
}

#[tokio::test]
async fn passed_in_subscriptions_keep_the_payload_limit() {
    let channel = Channel::new("solo", 4);
    let sse = RealtimeSse::new(RealtimeSseConfig::new().with_max_payload_bytes(8));
    let mut body = admitted(sse.subscribe(channel.subscribe())).await;
    channel.broadcast("big", "123456789").unwrap();
    channel.broadcast("fits", "12345678").unwrap();
    assert_eq!(
        next_chunk(&mut body).await.as_deref(),
        Some(&b"event: fits\ndata: 12345678\n\n"[..])
    );
}

const KEEP_ALIVE_BYTES: &[u8] = b": keep-alive\n\n";

#[test]
fn a_channel_with_streams_encodes_each_message_when_it_sends_it() {
    let channel = Channel::new("fan", 8);
    let mut frames = channel.subscribe_frames();
    let mut messages = channel.subscribe();
    assert_eq!(channel.broadcast("tick", "a"), Ok(2));
    let frame = frames.try_recv().unwrap();
    assert!(frame.is_encoded());
    assert_eq!(
        frame.for_stream(MAX_PAYLOAD_BYTES).as_deref(),
        Some(&b"event: tick\ndata: a\n\n"[..])
    );
    assert_eq!(messages.try_recv().unwrap().payload, "a");

    // A queue whose streams have all closed refuses the frame; the
    // receiver still counts.
    drop(frames);
    assert_eq!(channel.broadcast("tick", "b"), Ok(1));
    drop(messages);
    assert!(channel.broadcast("tick", "c").is_err());
}
