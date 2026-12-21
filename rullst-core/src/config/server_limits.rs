//! `[server]`: opt-in connection and request limits of [`crate::Server`].

use serde::Deserialize;

/// Opt-in limits of the HTTP server, read from the `[server]` table of
/// `Rullst.toml`. Every key is optional and none is set by default; an
/// unset key keeps the behaviour of a server without the limit. The
/// matching [`crate::Server`] builder method (named in each field) replaces
/// the value read here.
///
/// ```toml
/// [server]
/// request_head_timeout_seconds = 10
/// request_body_timeout_seconds = 30
/// max_connections = 1024
/// shutdown_drain_timeout_seconds = 20
/// ```
///
/// A timeout of `0` or over `86400`, or a `max_connections` of `0` or over
/// `1048576`, stops start-up with `ServerError::Configuration` naming the
/// key. See [`crate::Server::max_connections`] for what setting any of them
/// changes. Added in 13.1.0-rc.2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[non_exhaustive]
pub struct ServerConfig {
    /// Seconds a connection may take to send a complete request head,
    /// counted from when it is accepted or its previous response was sent
    /// ([`crate::Server::request_head_timeout`]).
    pub request_head_timeout_seconds: Option<u64>,
    /// Seconds a request may take to deliver its whole body, counted from
    /// when its head arrived ([`crate::Server::request_body_timeout`]).
    pub request_body_timeout_seconds: Option<u64>,
    /// Open connections the server holds at once
    /// ([`crate::Server::max_connections`]).
    pub max_connections: Option<u64>,
    /// Seconds in-flight requests get after the shutdown signal
    /// ([`crate::Server::shutdown_drain_timeout`]).
    pub shutdown_drain_timeout_seconds: Option<u64>,
}
