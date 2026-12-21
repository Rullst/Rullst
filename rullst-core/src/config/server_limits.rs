//! `[server]`: opt-in connection and request limits of [`crate::Server`].

use super::ConfigError;
use serde::Deserialize;
use std::time::Duration;

/// The longest `[server]` timeout, and the longest one the builder accepts:
/// 24 hours.
pub(crate) const MAX_TIMEOUT: Duration = Duration::from_secs(86_400);
/// The largest `max_connections`, from `[server]` or the builder.
pub(crate) const MAX_CONNECTIONS: usize = 1 << 20;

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
/// naming it at start-up. [`ServerConfig::validate`] and
/// [`ServerConfig::unknown_keys`] run the same checks without starting a
/// server (`cargo rullst doctor` reports both). See
/// [`crate::Server::max_connections`] for what setting any of them changes.
/// Added in 13.1.0-rc.2.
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

/// The `[server]` timeout `key` set to `seconds`, or the message that stops
/// start-up when it is not from 1 to 86,400 seconds.
pub(crate) fn file_timeout(key: &str, seconds: u64) -> Result<Duration, String> {
    if seconds == 0 || seconds > MAX_TIMEOUT.as_secs() {
        return Err(format!(
            "[server] {key} must be from 1 to 86400 seconds, got {seconds}"
        ));
    }
    Ok(Duration::from_secs(seconds))
}

/// `[server] max_connections` set to `value`, or the message that stops
/// start-up when it is not from 1 to 1,048,576.
pub(crate) fn file_max_connections(value: u64) -> Result<usize, String> {
    match usize::try_from(value) {
        Ok(value) if value != 0 && value <= MAX_CONNECTIONS => Ok(value),
        _ => Err(format!(
            "[server] max_connections must be from 1 to {MAX_CONNECTIONS}, got {value}"
        )),
    }
}

impl ServerConfig {
    /// Checks the ranges `Server` applies at start-up to the values read from
    /// `[server]`: each timeout from 1 to 86,400 seconds and
    /// `max_connections` from 1 to 1,048,576. The error names the first key
    /// out of range, in the order `Server` checks them. A builder method
    /// replaces its key's value, so `Server` does not check a value it
    /// replaced. Added in 13.1.0-rc.2.
    pub fn validate(&self) -> Result<(), ConfigError> {
        let invalid = ConfigError::InvalidServerConfiguration;
        let timeouts = [
            (
                "request_head_timeout_seconds",
                self.request_head_timeout_seconds,
            ),
            (
                "request_body_timeout_seconds",
                self.request_body_timeout_seconds,
            ),
        ];
        for (key, seconds) in timeouts {
            if let Some(seconds) = seconds {
                file_timeout(key, seconds).map_err(invalid)?;
            }
        }
        if let Some(value) = self.max_connections {
            file_max_connections(value).map_err(invalid)?;
        }
        let timeouts = [
            (
                "shutdown_drain_timeout_seconds",
                self.shutdown_drain_timeout_seconds,
            ),
            (
                "response_write_timeout_seconds",
                self.response_write_timeout_seconds,
            ),
        ];
        for (key, seconds) in timeouts {
            if let Some(seconds) = seconds {
                file_timeout(key, seconds).map_err(invalid)?;
            }
        }
        Ok(())
    }

    /// The keys of the `[server]` table of the `Rullst.toml` text `content`
    /// that [`ServerConfig`] does not have: reading the file ignores them,
    /// and `Server` logs a warning naming each at start-up. Text that is not
    /// TOML has none. Added in 13.1.0-rc.2.
    pub fn unknown_keys(content: &str) -> Vec<String> {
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
}

#[cfg(test)]
#[allow(clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn unknown_server_keys_are_named_and_known_ones_are_not() {
        let known = KNOWN_KEYS
            .iter()
            .map(|key| format!("{key} = 1\n"))
            .collect::<String>();
        assert!(ServerConfig::unknown_keys(&format!("[server]\n{known}")).is_empty());
        assert_eq!(
            ServerConfig::unknown_keys(
                "[server]\nmax_connection = 10\nport = 80\n[app]\nworkers = 2\n"
            ),
            ["max_connection", "port"]
        );
        assert!(ServerConfig::unknown_keys("[app]\nport = 3000\n").is_empty());
        assert!(ServerConfig::unknown_keys("server = 1\n").is_empty());
        assert!(ServerConfig::unknown_keys("not toml [").is_empty());
    }

    fn parse(toml: &str) -> ServerConfig {
        super::super::RullstConfig::from_toml(toml)
            .map(|config| config.server)
            .unwrap_or_else(|error| panic!("{toml}: {error}"))
    }

    #[test]
    fn values_at_the_bounds_are_valid() {
        assert_eq!(ServerConfig::default().validate(), Ok(()));
        for (seconds, connections) in [(1, 1), (86_400, 1_048_576)] {
            let keys = KNOWN_KEYS
                .iter()
                .map(|key| {
                    let value = if *key == "max_connections" {
                        connections
                    } else {
                        seconds
                    };
                    format!("{key} = {value}\n")
                })
                .collect::<String>();
            assert_eq!(parse(&format!("[server]\n{keys}")).validate(), Ok(()));
        }
    }

    #[test]
    fn each_value_out_of_range_names_its_key() {
        for key in KNOWN_KEYS {
            let (high, message) = if key == "max_connections" {
                (1_048_577, "must be from 1 to 1048576")
            } else {
                (86_401, "must be from 1 to 86400 seconds")
            };
            for value in [0, high] {
                assert_eq!(
                    parse(&format!("[server]\n{key} = {value}\n")).validate(),
                    Err(ConfigError::InvalidServerConfiguration(format!(
                        "[server] {key} {message}, got {value}"
                    ))),
                );
            }
        }
        // The first key out of range in start-up order is named.
        let three = parse(
            "[server]\nresponse_write_timeout_seconds = 0\nmax_connections = 0\nshutdown_drain_timeout_seconds = 0\n",
        );
        assert_eq!(
            three.validate().map_err(|error| error.to_string()),
            Err(
                "invalid server configuration: [server] max_connections must be from 1 to 1048576, got 0"
                    .to_string()
            )
        );
        let two = parse(
            "[server]\nresponse_write_timeout_seconds = 0\nshutdown_drain_timeout_seconds = 0\n",
        );
        assert_eq!(
            two.validate(),
            Err(ConfigError::InvalidServerConfiguration(
                "[server] shutdown_drain_timeout_seconds must be from 1 to 86400 seconds, got 0"
                    .to_string()
            ))
        );
    }
}
