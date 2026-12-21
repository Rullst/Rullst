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
/// response_write_timeout_seconds = 30
/// max_connections = 1024
/// shutdown_drain_timeout_seconds = 20
/// ```
///
/// A timeout of `0` or over `86400`, or a `max_connections` of `0` or over
/// `1048576`, stops start-up with `ServerError::Configuration` naming the
/// key. A key not listed here is ignored, and `Server` logs a warning
/// naming it at start-up. See [`crate::Server::max_connections`] for what
/// setting any of them changes. Added in 13.1.0-rc.2.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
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
    /// Seconds a connection may go without its client taking any of the
    /// bytes the server is writing ([`crate::Server::response_write_timeout`]).
    pub response_write_timeout_seconds: Option<u64>,
}

/// The keys of `[server]`.
const KNOWN_KEYS: [&str; 5] = [
    "request_head_timeout_seconds",
    "request_body_timeout_seconds",
    "max_connections",
    "shutdown_drain_timeout_seconds",
    "response_write_timeout_seconds",
];

/// The keys of the `[server]` table of the `Rullst.toml` text `content` that
/// [`ServerConfig`] does not have, which deserializing it ignores.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub(crate) fn unknown_server_keys(content: &str) -> Vec<String> {
    let Ok(document) = content.parse::<toml::Table>() else {
        return Vec::new();
    };
    match document.get("server").and_then(toml::Value::as_table) {
        Some(table) => table
            .keys()
            .filter(|key| !KNOWN_KEYS.contains(&key.as_str()))
            .cloned()
            .collect(),
        None => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_server_keys_are_named_and_known_ones_are_not() {
        let known = KNOWN_KEYS
            .iter()
            .map(|key| format!("{key} = 1\n"))
            .collect::<String>();
        assert!(unknown_server_keys(&format!("[server]\n{known}")).is_empty());
        assert_eq!(
            unknown_server_keys("[server]\nmax_connection = 10\nport = 80\n[app]\nworkers = 2\n"),
            ["max_connection", "port"]
        );
        assert!(unknown_server_keys("[app]\nport = 3000\n").is_empty());
        assert!(unknown_server_keys("server = 1\n").is_empty());
        assert!(unknown_server_keys("not toml [").is_empty());
    }
}
