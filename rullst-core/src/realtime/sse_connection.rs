//! One open Server-Sent Events stream: its state and the loop that turns
//! channel messages into events.

use super::super::RealtimeMessage;
use super::super::revalidation::{self, Revalidate, Revalidator};
use super::super::sse_frame::{KEEP_ALIVE, SseFrame};
use axum::body::Bytes;
use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{OwnedSemaphorePermit, broadcast, watch};
use tokio::time::Instant;

/// Where a stream's messages come from.
pub(super) enum Feed {
    /// A subscription the caller passed in; each message is encoded for
    /// this stream alone.
    Messages(broadcast::Receiver<RealtimeMessage>),
    /// A channel's frames, encoded once and shared by all its streams.
    Frames(broadcast::Receiver<Arc<SseFrame>>),
}

impl Feed {
    /// The next message's bytes, or `Err` with its payload length when this
    /// stream skips it. Cancel safe: nothing is awaited after the receive.
    async fn recv(
        &mut self,
        max_payload_bytes: usize,
    ) -> Result<Result<Bytes, usize>, broadcast::error::RecvError> {
        Ok(match self {
            Self::Messages(receiver) => {
                let message = receiver.recv().await?;
                let frame = SseFrame::new(&message.event, &message.payload, max_payload_bytes);
                bytes_for(&frame, max_payload_bytes)
            }
            Self::Frames(receiver) => {
                let frame = receiver.recv().await?;
                bytes_for(&frame, max_payload_bytes)
            }
        })
    }
}

fn bytes_for(frame: &SseFrame, max_payload_bytes: usize) -> Result<Bytes, usize> {
    frame
        .for_stream(max_payload_bytes)
        .ok_or(frame.payload_len())
}

/// The state of one open stream; dropping it releases the connection slot.
pub(super) struct Connection<R> {
    pub(super) feed: Feed,
    pub(super) revalidator: Option<Revalidator<R>>,
    pub(super) shutdown: watch::Receiver<bool>,
    /// Keeps the signal alive after every [`RealtimeSse`](super::RealtimeSse)
    /// clone is dropped, so that only
    /// [`RealtimeSse::shutdown`](super::RealtimeSse::shutdown) ends the stream.
    pub(super) _shutdown_sender: Arc<watch::Sender<bool>>,
    pub(super) deadline: Instant,
    pub(super) keep_alive: Duration,
    /// When the stream sends a keep-alive comment unless an event goes first.
    pub(super) keep_alive_at: Instant,
    pub(super) max_payload_bytes: usize,
    pub(super) _permit: OwnedSemaphorePermit,
}

/// What woke the stream.
enum Wake {
    Revalidate,
    Received(Result<Result<Bytes, usize>, broadcast::error::RecvError>),
    KeepAlive,
}

pub(super) async fn next_event<R: Revalidate>(
    mut connection: Connection<R>,
) -> Option<(Result<Bytes, Infallible>, Connection<R>)> {
    loop {
        // Yields when the task's budget runs out, so this loop never holds
        // the runtime even if every branch below were ready at once.
        tokio::task::consume_budget().await;
        let max_payload_bytes = connection.max_payload_bytes;
        let wake = tokio::select! {
            biased;
            _ = connection.shutdown.wait_for(|stopped| *stopped) => return None,
            () = tokio::time::sleep_until(connection.deadline) => return None,
            () = revalidation::due(&mut connection.revalidator) => Wake::Revalidate,
            received = connection.feed.recv(max_payload_bytes) => Wake::Received(received),
            () = tokio::time::sleep_until(connection.keep_alive_at) => Wake::KeepAlive,
        };
        // A due check runs here, outside the `select!`, so that messages
        // arriving meanwhile cannot cancel it.
        let bytes = match wake {
            Wake::Revalidate => {
                if let Some(revalidator) = connection.revalidator.as_mut()
                    && !revalidator.check().await
                {
                    tracing::debug!(
                        target: "rullst::realtime",
                        "ended a server-sent event stream whose request is no longer valid"
                    );
                    return None;
                }
                continue;
            }
            Wake::KeepAlive => Bytes::from_static(KEEP_ALIVE),
            Wake::Received(Ok(Ok(bytes))) => bytes,
            Wake::Received(Ok(Err(payload_bytes))) => {
                tracing::debug!(
                    target: "rullst::realtime",
                    payload_bytes,
                    "skipped a realtime message that cannot be sent as a server-sent event"
                );
                continue;
            }
            Wake::Received(Err(broadcast::error::RecvError::Lagged(missed))) => {
                tracing::debug!(
                    target: "rullst::realtime",
                    missed,
                    "ended a server-sent event stream that fell behind its channel"
                );
                return None;
            }
            Wake::Received(Err(broadcast::error::RecvError::Closed)) => return None,
        };
        // Like Axum's keep-alive, any event postpones the next comment.
        connection.keep_alive_at = Instant::now() + connection.keep_alive;
        return Some((Ok(bytes), connection));
    }
}
