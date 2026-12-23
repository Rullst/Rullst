//! Limits of the opt-in SMTP connection reuse.

use crate::error::MailError;
use std::time::Duration;

/// Opt-in reuse of SMTP connections by an
/// [`SmtpDriver`](super::SmtpDriver) (13.1.0).
///
/// Without it the driver opens and closes one connection per message. With it,
/// a connection that delivered a message is kept open and carries the next
/// one, which saves the DNS lookup, TCP and TLS handshakes and `AUTH`.
///
/// | Limit | Default | Range |
/// | :--- | ---: | :--- |
/// | [`max_connections`](Self::max_connections) | 3 | 1 to 100 |
/// | [`idle_timeout`](Self::idle_timeout) | 30 s | 1 to 600 s |
/// | [`messages_per_connection`](Self::messages_per_connection) | 100 | 1 to 10,000 |
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct SmtpReuse {
    pub(super) max_connections: u32,
    pub(super) idle_timeout: Duration,
    pub(super) messages_per_connection: u32,
}

impl Default for SmtpReuse {
    fn default() -> Self {
        Self {
            max_connections: 3,
            idle_timeout: Duration::from_secs(30),
            messages_per_connection: 100,
        }
    }
}

impl SmtpReuse {
    /// The default limits.
    pub fn new() -> Self {
        Self::default()
    }

    /// The most connections one driver holds open, busy and idle together
    /// (1 to 100). A send that finds all of them busy waits for one.
    pub fn max_connections(mut self, connections: u32) -> Result<Self, MailError> {
        self.max_connections = in_range("SMTP reuse max_connections", connections, 100)?;
        Ok(self)
    }

    /// How long an unused connection stays open (1 to 600 whole seconds).
    /// Keep it below the relay's own idle limit.
    pub fn idle_timeout(mut self, timeout: Duration) -> Result<Self, MailError> {
        if timeout.subsec_nanos() != 0 {
            return Err(MailError::ConfigError(
                "SMTP reuse idle_timeout must be a whole number of seconds".to_string(),
            ));
        }
        let seconds = u32::try_from(timeout.as_secs()).unwrap_or(u32::MAX);
        in_range("SMTP reuse idle_timeout seconds", seconds, 600)?;
        self.idle_timeout = timeout;
        Ok(self)
    }

    /// How many messages one connection carries before it is closed
    /// (1 to 10,000).
    pub fn messages_per_connection(mut self, messages: u32) -> Result<Self, MailError> {
        self.messages_per_connection =
            in_range("SMTP reuse messages_per_connection", messages, 10_000)?;
        Ok(self)
    }
}

fn in_range(name: &str, value: u32, maximum: u32) -> Result<u32, MailError> {
    if (1..=maximum).contains(&value) {
        Ok(value)
    } else {
        Err(MailError::ConfigError(format!(
            "{name} must be from 1 to {maximum}"
        )))
    }
}
