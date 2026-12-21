//! The Server-Sent Events encoding of channel messages.
//!
//! A channel opened by [`super::RealtimeSse::channel`] encodes each message
//! once, when it is published, and every stream of the channel writes the
//! same bytes: a subscriber costs a reference count, not a copy of the
//! payload. The encoding is byte for byte the one Axum's `sse::Event` writes.

use super::{MAX_EVENT_BYTES, MAX_PAYLOAD_BYTES, RealtimeError, validate_name};
use axum::body::Bytes;
use std::time::Duration;

/// The comment an idle stream sends every keep-alive interval.
pub(crate) const KEEP_ALIVE: &[u8] = b": keep-alive\n\n";

/// One message as Server-Sent Events streams send it.
#[derive(Debug)]
pub(crate) struct SseFrame {
    payload_len: usize,
    /// `None` when no stream can send the message: the event name is not
    /// 1–128 bytes of `[A-Za-z0-9._:/-]`, or the payload is larger than the
    /// limit it was encoded for.
    encoded: Option<Bytes>,
}

impl SseFrame {
    /// Encodes the message unless SSE cannot carry it or its payload is
    /// larger than `max_payload_bytes` (at most [`MAX_PAYLOAD_BYTES`] counts).
    pub(crate) fn new(event: &str, payload: &str, max_payload_bytes: usize) -> Self {
        let sendable = payload.len() <= max_payload_bytes.min(MAX_PAYLOAD_BYTES)
            && validate_name(event, MAX_EVENT_BYTES, RealtimeError::InvalidEvent).is_ok();
        Self {
            payload_len: payload.len(),
            encoded: sendable.then(|| encode_event(event, payload)),
        }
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
        self.encoded.clone()
    }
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
