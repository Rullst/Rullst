//! The time bounds of a streamed reply (13.1).
//!
//! A healthy streamed reply can last far longer than a whole-request
//! deadline, so a stream is not bounded by the request timeout. Instead its
//! response headers must arrive within the request timeout, every read of the
//! body must return within the idle timeout (the request timeout unless
//! `with_stream_idle_timeout` sets another) and the whole reply must end
//! within the total timeout: 10 minutes, or the request timeout when that is
//! longer, unless `with_stream_total_timeout` sets another.

use std::time::Duration;

/// The total timeout of a stream when neither `with_stream_total_timeout`
/// nor a longer request timeout sets another.
pub(super) const DEFAULT_STREAM_TOTAL_TIMEOUT: Duration = Duration::from_secs(10 * 60);

/// The stream timeouts a provider was configured with; `None` follows the
/// provider's request timeout as described in the module documentation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct StreamTimeouts {
    idle: Option<Duration>,
    total: Option<Duration>,
}

impl StreamTimeouts {
    /// No stream timeout configured.
    pub(super) const UNSET: Self = Self {
        idle: None,
        total: None,
    };

    pub(super) fn with_idle(self, idle: Duration) -> Self {
        Self {
            idle: Some(idle),
            ..self
        }
    }

    pub(super) fn with_total(self, total: Duration) -> Self {
        Self {
            total: Some(total),
            ..self
        }
    }

    /// The bounds of one stream of a provider whose request timeout is
    /// `request_timeout`.
    pub(super) fn bounds(self, request_timeout: Duration) -> StreamBounds {
        StreamBounds {
            headers: request_timeout,
            idle: self.idle.unwrap_or(request_timeout),
            total: self
                .total
                .unwrap_or(DEFAULT_STREAM_TOTAL_TIMEOUT.max(request_timeout)),
        }
    }
}

/// The bounds `sse::read_stream` applies to one streamed request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct StreamBounds {
    /// From sending the request until the response headers arrive.
    pub(super) headers: Duration,
    /// For each read of the response body, the first one included.
    pub(super) idle: Duration,
    /// From sending the request until the reply ends.
    pub(super) total: Duration,
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn seconds(seconds: u64) -> Duration {
        Duration::from_secs(seconds)
    }

    #[test]
    fn unset_timeouts_follow_the_request_timeout_and_a_ten_minute_cap() {
        assert_eq!(
            StreamTimeouts::UNSET.bounds(seconds(30)),
            StreamBounds {
                headers: seconds(30),
                idle: seconds(30),
                total: seconds(600),
            }
        );
        // A request timeout longer than ten minutes also lengthens the cap,
        // so a stream that the request timeout allowed is still allowed.
        assert_eq!(
            StreamTimeouts::UNSET.bounds(seconds(900)),
            StreamBounds {
                headers: seconds(900),
                idle: seconds(900),
                total: seconds(900),
            }
        );
    }

    #[test]
    fn explicit_timeouts_replace_the_defaults_independently() {
        let idle = StreamTimeouts::UNSET.with_idle(seconds(5));
        assert_eq!(
            idle.bounds(seconds(30)),
            StreamBounds {
                headers: seconds(30),
                idle: seconds(5),
                total: seconds(600),
            }
        );
        let both = idle.with_total(seconds(60));
        assert_eq!(
            both.bounds(seconds(900)),
            StreamBounds {
                headers: seconds(900),
                idle: seconds(5),
                total: seconds(60),
            }
        );
        assert_eq!(
            StreamTimeouts::UNSET
                .with_total(seconds(60))
                .with_idle(seconds(5)),
            both
        );
    }
}
