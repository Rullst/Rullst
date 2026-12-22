//! The Server-Sent Events encoding of channel messages.
//!
//! A channel opened by [`super::RealtimeSse::channel`] encodes each message
//! once, when the first of its streams sends it, and every stream of the
//! channel writes the same bytes: a subscriber costs a reference count, not
//! a copy of the payload. The encoding is byte for byte the one Axum's
//! `sse::Event` writes.

use super::{MAX_EVENT_BYTES, MAX_PAYLOAD_BYTES, RealtimeError, validate_name};
use axum::body::Bytes;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Duration;

/// The comment an idle stream sends every keep-alive interval.
pub(crate) const KEEP_ALIVE: &[u8] = b": keep-alive\n\n";

/// One message as Server-Sent Events streams send it.
#[derive(Debug)]
pub(crate) struct SseFrame {
    payload_len: usize,
    /// The event name and payload of a [`Self::deferred`] frame, until a
    /// stream encodes them.
    pending: Mutex<Option<(Box<str>, Box<str>)>>,
    /// `None` when no stream can send the message: the event name is not
    /// 1–128 bytes of `[A-Za-z0-9._:/-]`, or the payload is larger than the
    /// limit it was made for.
    encoded: OnceLock<Option<Bytes>>,
}

impl SseFrame {
    /// Encodes the message now unless SSE cannot carry it or its payload is
    /// larger than `max_payload_bytes` (at most [`MAX_PAYLOAD_BYTES`] counts).
    pub(crate) fn new(event: &str, payload: &str, max_payload_bytes: usize) -> Self {
        let encoded =
            sendable(event, payload, max_payload_bytes).then(|| encode_event(event, payload));
        Self {
            payload_len: payload.len(),
            pending: Mutex::new(None),
            encoded: OnceLock::from(encoded),
        }
    }

    /// Keeps a copy of the message for the first stream that sends it to
    /// encode, so a channel publishes to its frame queue without encoding a
    /// message that no stream receives.
    pub(crate) fn deferred(event: &str, payload: &str) -> Self {
        let pending =
            sendable(event, payload, MAX_PAYLOAD_BYTES).then(|| (event.into(), payload.into()));
        Self {
            payload_len: payload.len(),
            pending: Mutex::new(pending),
            encoded: OnceLock::new(),
        }
    }

    /// Whether the frame has been encoded.
    #[cfg(test)]
    pub(crate) fn is_encoded(&self) -> bool {
        self.encoded.get().is_some()
    }

    /// Length of the message's payload in bytes.
    pub(crate) fn payload_len(&self) -> usize {
        self.payload_len
    }

    /// The bytes a stream whose payload limit is `max_payload_bytes` sends,
    /// or `None` when it skips the message.
    pub(crate) fn for_stream(&self, max_payload_bytes: usize) -> Option<Bytes> {
        if self.payload_len > max_payload_bytes {
            return None;
        }
        self.encoded
            .get_or_init(|| {
                let pending = self
                    .pending
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .take();
                pending.map(|(event, payload)| encode_event(&event, &payload))
            })
            .clone()
    }
}

/// Whether a stream can send `event` with `payload` under a payload limit of
/// `max_payload_bytes` (at most [`MAX_PAYLOAD_BYTES`] counts).
fn sendable(event: &str, payload: &str, max_payload_bytes: usize) -> bool {
    payload.len() <= max_payload_bytes.min(MAX_PAYLOAD_BYTES)
        && validate_name(event, MAX_EVENT_BYTES, RealtimeError::InvalidEvent).is_ok()
}

/// `event: <name>`, then one `data:` line per line of the payload (none for
/// an empty payload), then a blank line. Like Axum, a line ends after each
/// `\n` and each `\r`, so `\r\n` counts as two line ends.
fn encode_event(event: &str, payload: &str) -> Bytes {
    const DATA: &[u8] = b"data: ";
    let payload = payload.as_bytes();
    let lines = payload
        .iter()
        .filter(|byte| is_line_end(byte))
        .count()
        .saturating_add(1);
    // `event: `, the name, the `data: ` of each line and three line ends.
    let mut buffer = Vec::with_capacity(
        payload
            .len()
            .saturating_add(event.len())
            .saturating_add(DATA.len().saturating_mul(lines))
            .saturating_add(10),
    );
    buffer.extend_from_slice(b"event: ");
    buffer.extend_from_slice(event.as_bytes());
    buffer.push(b'\n');
    if !payload.is_empty() {
        buffer.extend_from_slice(DATA);
        for line in payload.split_inclusive(is_line_end) {
            buffer.extend_from_slice(line);
            if line.last().is_some_and(is_line_end) {
                buffer.extend_from_slice(DATA);
            }
        }
        buffer.push(b'\n');
    }
    buffer.push(b'\n');
    Bytes::from(buffer)
}

fn is_line_end(byte: &u8) -> bool {
    matches!(byte, b'\n' | b'\r')
}

/// The `retry:` field in whole milliseconds, as an event of its own.
pub(crate) fn encode_retry(delay: Duration) -> Bytes {
    Bytes::from(format!("retry: {}\n\n", delay.as_millis()))
}

#[cfg(test)]
#[path = "sse_frame_tests.rs"]
mod tests;
