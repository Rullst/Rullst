//! Opt-in connection and request limits of [`Server`]: the request-head and
//! request-body read deadlines, the response write-stall limit, the
//! open-connection limit and the shutdown drain deadline (`[server]` in `Rullst.toml`, or the builder methods
//! below, which replace it).

use super::builder::{Server, ServerError};
use crate::config::{
    MAX_CONNECTIONS, MAX_TIMEOUT, ServerConfig, file_max_connections, file_timeout,
};
use std::time::Duration;

mod body_deadline;
mod connections;
mod stream_end;

pub(crate) use body_deadline::apply_body_deadline;
pub(crate) use stream_end::StreamEnd;
use stream_end::{EndingListener, connection_service};

/// The limits a [`Server`] applies; `None` leaves a limit off.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Limits {
    pub(crate) head_timeout: Option<Duration>,
    pub(crate) body_timeout: Option<Duration>,
    pub(crate) max_connections: Option<usize>,
    pub(crate) drain_timeout: Option<Duration>,
    pub(crate) write_timeout: Option<Duration>,
}

impl Limits {
    /// Whether any limit is set, so that the server accepts connections
    /// with its own HTTP/1.1 loop instead of `axum::serve`.
    fn any(self) -> bool {
        self.head_timeout.is_some()
            || self.body_timeout.is_some()
            || self.max_connections.is_some()
            || self.drain_timeout.is_some()
            || self.write_timeout.is_some()
    }

    /// The limits set on the builder, each replacing the one of `file`
    /// (`[server]`), validated.
    pub(crate) fn resolve(self, file: &ServerConfig) -> Result<Self, ServerError> {
        Ok(Self {
            head_timeout: timeout(
                self.head_timeout,
                file.request_head_timeout_seconds,
                ("request_head_timeout", "request_head_timeout_seconds"),
            )?,
            body_timeout: timeout(
                self.body_timeout,
                file.request_body_timeout_seconds,
                ("request_body_timeout", "request_body_timeout_seconds"),
            )?,
            max_connections: connections_limit(self.max_connections, file.max_connections)?,
            drain_timeout: timeout(
                self.drain_timeout,
                file.shutdown_drain_timeout_seconds,
                ("shutdown_drain_timeout", "shutdown_drain_timeout_seconds"),
            )?,
            write_timeout: timeout(
                self.write_timeout,
                file.response_write_timeout_seconds,
                ("response_write_timeout", "response_write_timeout_seconds"),
            )?,
        })
    }
}

/// A timeout from the builder (`method`) or else from `[server]` (`key`).
fn timeout(
    builder: Option<Duration>,
    file: Option<u64>,
    (method, key): (&str, &str),
) -> Result<Option<Duration>, ServerError> {
    match (builder, file) {
        (Some(value), _) if value.is_zero() || value > MAX_TIMEOUT => {
            Err(ServerError::Configuration(format!(
                "Server::{method} must be more than zero and at most 24 hours, got {value:?}"
            )))
        }
        (Some(value), _) => Ok(Some(value)),
        (None, Some(seconds)) => file_timeout(key, seconds)
            .map(Some)
            .map_err(ServerError::Configuration),
        (None, None) => Ok(None),
    }
}

/// `max_connections` from the builder or else from `[server]`.
fn connections_limit(
    builder: Option<usize>,
    file: Option<u64>,
) -> Result<Option<usize>, ServerError> {
    match (builder, file) {
        (Some(value), _) if value == 0 || value > MAX_CONNECTIONS => {
            Err(ServerError::Configuration(format!(
                "Server::max_connections must be from 1 to {MAX_CONNECTIONS}, got {value}"
            )))
        }
        (Some(value), _) => Ok(Some(value)),
        (None, Some(value)) => file_max_connections(value)
            .map(Some)
            .map_err(ServerError::Configuration),
        (None, None) => Ok(None),
    }
}

/// Serves `app` on `listener` until `shutdown` resolves and the accepted
/// requests are done: with `axum::serve` when no limit is set, as before
/// these limits existed, and with the limited HTTP/1.1 loop otherwise. Both
/// end a response stream at its longest lifetime although its client reads
/// nothing ([`stream_end`]). The request-body deadline is a layer of `app`
/// ([`apply_body_deadline`]), not part of this loop.
pub(crate) async fn serve<F>(
    listener: tokio::net::TcpListener,
    app: axum::Router,
    limits: Limits,
    shutdown: F,
) -> std::io::Result<()>
where
    F: std::future::Future<Output = ()> + Send + 'static,
{
    // As `into_make_service_with_connect_info` does: builds the routes once
    // instead of for each request.
    let app: axum::Router = app.with_state(());
    if limits.any() {
        connections::serve(listener, app, limits, shutdown).await
    } else {
        let make_service = tower::service_fn(
            move |connection: axum::serve::IncomingStream<'_, EndingListener>| {
                std::future::ready(Ok::<_, std::convert::Infallible>(connection_service(
                    app.clone(),
                    *connection.remote_addr(),
                    connection.io().end(),
                )))
            },
        );
        axum::serve(EndingListener(listener), make_service)
            .with_graceful_shutdown(shutdown)
            .await
    }
}

impl Server {
    /// Closes a connection that has not sent a complete request head within
    /// `timeout` of being accepted, or of its previous response on a
    /// keep-alive connection, so this is also the idle limit of a keep-alive
    /// connection. The connection is closed without a response. Off by
    /// default; `[server] request_head_timeout_seconds` sets it from
    /// `Rullst.toml`, and this method replaces that value.
    ///
    /// Setting this or any other limit of this group changes how the server
    /// accepts connections; see [`Self::max_connections`]. A value of zero
    /// or over 24 hours stops start-up with [`ServerError::Configuration`].
    /// Added in 13.1.0-rc.2.
    pub fn request_head_timeout(mut self, timeout: Duration) -> Self {
        self.limits.head_timeout = Some(timeout);
        self
    }

    /// Ends a request whose body has not been fully received within
    /// `timeout` of its head, so that a client that sends part of a body
    /// and stops no longer holds the memory of what it sent. Off by default;
    /// `[server] request_body_timeout_seconds` sets it from `Rullst.toml`,
    /// and this method replaces that value.
    ///
    /// The deadline covers the whole body, not the gap between two parts:
    /// a body still arriving steadily is cut at the deadline too, so set it
    /// above the time your largest accepted upload takes on the slowest
    /// connection you serve. When it passes while something (the WAF, the
    /// CSRF check, an extractor or a handler streaming the body) waits for
    /// the next part, that read fails and the response is `408 Request
    /// Timeout` with `Connection: close`, whatever the reader answered; the
    /// connection then closes without reading the rest of the body. A client
    /// still sending at that moment may see a connection reset instead of
    /// the `408`: the system answers the bytes still arriving with a reset,
    /// and some clients (Windows ones always) discard a response they had
    /// received when the reset arrives. A body read to its end before the
    /// deadline, a request without a body and the time a handler takes
    /// after reading the body are not affected, nor are server-sent events
    /// and WebSocket messages, which are not request bodies.
    ///
    /// Setting this or any other limit of this group changes how the server
    /// accepts connections; see [`Self::max_connections`]. A value of zero
    /// or over 24 hours stops start-up with [`ServerError::Configuration`].
    /// Added in 13.1.0-rc.2.
    pub fn request_body_timeout(mut self, timeout: Duration) -> Self {
        self.limits.body_timeout = Some(timeout);
        self
    }

    /// Holds at most `limit` open connections at once. Off by default;
    /// `[server] max_connections` sets it from `Rullst.toml`, and this
    /// method replaces that value. A value of zero or over 1,048,576 stops
    /// start-up with [`ServerError::Configuration`].
    ///
    /// At the limit the server stops accepting: further connections wait in
    /// the operating system's listen queue, and are accepted as open ones
    /// close (once the queue is full the system refuses or drops them). A
    /// connection counts until its socket closes, including keep-alive
    /// connections between requests, server-sent event streams and
    /// WebSocket connections after their upgrade. Combine it with
    /// [`Self::request_head_timeout`], [`Self::request_body_timeout`] and
    /// [`Self::response_write_timeout`]: without them a client that opens
    /// `limit` connections and sends nothing, only part of a request, or
    /// never reads its response, holds every place.
    ///
    /// Even with all three, a place is held as long as its client keeps
    /// making progress: a client that completes a request within every head
    /// deadline, reads a response that fits the send buffer a little at a
    /// time, or keeps a
    /// server-sent event stream or WebSocket open keeps its place. At the
    /// limit such connections stop every new accept, health probes
    /// included, so limit connections per client address in the reverse
    /// proxy. Each place can also hold one buffered request body (up to
    /// 1 MiB where the WAF or CSRF check reads it) for as long as the body
    /// deadline allows, so size the limit by memory as well as by file
    /// descriptors.
    ///
    /// Setting any limit of this group ([`Self::request_head_timeout`],
    /// [`Self::request_body_timeout`], [`Self::response_write_timeout`],
    /// this one or [`Self::shutdown_drain_timeout`], or their `[server]`
    /// keys) makes
    /// the server accept connections with its own loop, which speaks
    /// HTTP/1.1 only (with upgrades). Without them the server also accepts
    /// HTTP/2 over cleartext from a client that starts with the HTTP/2
    /// preface, when the build enables hyper's HTTP/2 support; with them
    /// such a connection is closed, and the first one is logged. With HTTP/1.1 a connection carries one
    /// request at a time, so this limit also bounds the requests and request
    /// bodies in progress. The development hot-reload server
    /// ([`Self::new_hot`]) ignores the whole group. Added in 13.1.0-rc.2.
    pub fn max_connections(mut self, limit: usize) -> Self {
        self.limits.max_connections = Some(limit);
        self
    }

    /// Gives the requests in progress at most `timeout` after the shutdown
    /// signal, then closes their connections, which cancels their handlers,
    /// and returns. Off by default: the server then waits for every request
    /// in progress, however long it takes, as before.
    /// `[server] shutdown_drain_timeout_seconds` sets it from `Rullst.toml`,
    /// and this method replaces that value.
    ///
    /// The deadline starts when the shutdown future resolves (the signal, or
    /// the future given to [`Self::run_with_shutdown`]); the server stops
    /// accepting then, and closes idle keep-alive connections at once. A
    /// response still streaming at the deadline, such as a server-sent event
    /// stream, is cut there. WebSocket connections are not part of the drain
    /// (the server never waited for them): they end when the process exits.
    /// Set it below the time your orchestrator waits between its stop signal
    /// and killing the process. A value of zero or over 24 hours stops
    /// start-up with [`ServerError::Configuration`]. Setting it changes how
    /// the server accepts connections; see [`Self::max_connections`]. Added
    /// in 13.1.0-rc.2.
    pub fn shutdown_drain_timeout(mut self, timeout: Duration) -> Self {
        self.limits.drain_timeout = Some(timeout);
        self
    }

    /// Closes a connection whose client has taken none of the bytes the
    /// server is writing for `timeout`, so that a client that never reads
    /// its response no longer holds the connection (and its place under
    /// [`Self::max_connections`]). Off by default;
    /// `[server] response_write_timeout_seconds` sets it from
    /// `Rullst.toml`, and this method replaces that value.
    ///
    /// It times a stall, not a response: the clock starts when a write
    /// finds the socket's send buffer full and restarts each time the
    /// system reports room in it again, so a long download is not cut while
    /// the client keeps up, but a client that reads a large response too
    /// slowly is (see below). A connection with nothing to write is never
    /// timed: a server-sent event stream or WebSocket that is quiet on the
    /// server's side stays open, and one whose client stops reading is
    /// closed once the bytes the server sends it stall that long. The same
    /// applies to WebSocket messages after the upgrade. The operating system
    /// buffers some bytes before a write waits (often hundreds of KiB to a
    /// few MiB on a fast link), so a response smaller than that completes
    /// on the server's side whatever the client does. Progress is seen when
    /// the system reports room in that buffer, which Linux does once about a
    /// third of it is free: a download is not cut while the client takes
    /// about a third of the send buffer (up to about 1.4 MiB with Linux's
    /// default 4 MiB maximum, `net.ipv4.tcp_wmem`) within each `timeout`,
    /// and a slower reader of a large response is cut. Plan for about
    /// 1.5 MiB per limit: a 30-second limit keeps readers of about
    /// 100 KiB/s or more.
    ///
    /// With any limit of this group set, each write hands the system at most
    /// 256 KiB, because Windows takes the whole of a write of any size while
    /// the send buffer is not full: a large response body would otherwise
    /// be taken at once and its connection closed, its place under
    /// [`Self::max_connections`] freed, with the system still holding the
    /// response for a client that never reads it. Linux and macOS take only
    /// what fits, so on them the cap costs at most a system call per
    /// 256 KiB. On Windows the bytes a client can leave unread are about the
    /// send buffer plus 256 KiB. The loopback tests of these limits run on
    /// Linux, macOS and Windows.
    ///
    /// Setting it changes how the server accepts connections; see
    /// [`Self::max_connections`]. A value of zero or over 24 hours stops
    /// start-up with [`ServerError::Configuration`]. Added in 13.1.0-rc.2.
    pub fn response_write_timeout(mut self, timeout: Duration) -> Self {
        self.limits.write_timeout = Some(timeout);
        self
    }
}

#[cfg(test)]
#[path = "limits_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "limits_loopback_tests.rs"]
mod loopback_tests;

#[cfg(test)]
#[path = "limits_connection_tests.rs"]
mod connection_tests;

#[cfg(test)]
#[path = "limits_drain_tests.rs"]
mod drain_tests;

#[cfg(test)]
#[path = "limits_write_tests.rs"]
mod write_tests;

#[cfg(test)]
#[path = "limits_waf_bytes_cost_tests.rs"]
mod waf_bytes_cost;
