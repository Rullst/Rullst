//! Two-level limit on the verified socket peer: per IPv4 address or IPv6 /64,
//! and an aggregate ceiling per IPv6 /48.

use super::{Charge, RateLimitError, RateLimiter, Refused};
use axum::{
    extract::Request,
    http::{HeaderValue, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use rullst_core::config::{RullstConfig, SecurityConfig};
use std::net::IpAddr;
use std::ops::RangeInclusive;
use std::sync::OnceLock;
use std::time::Duration;

/// Requests per minute of one IPv4 address or IPv6 /64.
const PER_PEER_PER_MINUTE: u64 = 120;
/// Requests per minute of all IPv6 clients of one /48, unless configured.
const DEFAULT_IPV6_48_PER_MINUTE: u64 = 480;
/// Accepted /48 ceilings: never below the per-client limit, and small enough
/// that one /48, holding keys of at most two consecutive windows, keeps to
/// about half of the 16,384-key per-client table. Core's
/// `SecurityConfig::validate` applies the same range to the setting.
const IPV6_48_PER_MINUTE_RANGE: RangeInclusive<u64> = PER_PEER_PER_MINUTE..=4_096;
const WINDOW: Duration = Duration::from_secs(60);

/// Rate-limit key for a verified transport peer.
///
/// IPv4 peers are keyed per address. IPv6 peers are keyed per /64, the
/// smallest prefix normally delegated to one subscriber, so rotating source
/// addresses inside it neither yields fresh budgets nor fills the bounded
/// identity table. IPv4-mapped IPv6 addresses are keyed as IPv4.
pub(super) fn peer_rate_limit_key(ip: IpAddr) -> String {
    match ip.to_canonical() {
        IpAddr::V4(address) => address.to_string(),
        IpAddr::V6(address) => {
            let [a, b, c, d, ..] = address.segments();
            format!("{a:x}:{b:x}:{c:x}:{d:x}::/64")
        }
    }
}

/// Aggregate /48 prefix key for canonical IPv6 peers.
///
/// Refusing at this ceiling before inserting per-/64 keys prevents a single
/// /48 allocation (up to 65,536 /64s) from filling the bounded identity table
/// and blocking unrelated peers.
pub(super) fn ipv6_48_prefix_key(ip: IpAddr) -> Option<String> {
    match ip.to_canonical() {
        IpAddr::V4(_) => None,
        IpAddr::V6(address) => {
            let [a, b, c, ..] = address.segments();
            Some(format!("{a:x}:{b:x}:{c:x}::/48"))
        }
    }
}

/// The limiter of [`rate_limit_middleware`] and [`peer_rate_limit_middleware`]:
/// fixed one-minute windows of 120 requests per IPv4 address or IPv6 /64 of
/// the verified socket peer, plus a ceiling on the requests that all IPv6
/// clients of one /48 make together (480 unless configured).
///
/// The ceiling stops a client that rotates /64s inside its allocation from
/// filling the 16,384-key per-client table, which would refuse every new
/// client. It accepts 120 to 4,096 requests per minute:
///
/// - below 120, one IPv6 client would be refused by its /48 before its own
///   limit, so the per-client limit would mean nothing for IPv6;
/// - above 4,096, one /48 could hold more than about half of the per-client
///   table (a client's key lasts one window from its first request, and the
///   /48 window restarts on its own, so a /48 can hold keys of two windows).
///
/// The ceiling cannot be turned off: without it, one routed /48 (65,536 /64s)
/// fills the table within a minute and every new client is refused until the
/// keys expire. An application whose clients share large prefixes uses Core's
/// `rullst::rate_limit_middleware`, which has no /48 ceiling, or its own
/// middleware on [`RateLimiter::check`].
///
/// A request its own /64 limit refuses is not counted against the /48, so one
/// client cannot use up the shared budget alone. Clones share the tables;
/// each [`PeerRateLimiter::new`] has its own. The tables are process-local.
/// Added in 13.1.0; the type existed privately behind
/// [`rate_limit_middleware`] before.
///
/// ```
/// use rullst_security::PeerRateLimiter;
///
/// let limiter = PeerRateLimiter::new().try_with_ipv6_48_per_minute(960)?;
/// assert_eq!(limiter.ipv6_48_per_minute(), 960);
/// assert!(PeerRateLimiter::new().try_with_ipv6_48_per_minute(100).is_err());
/// # Ok::<(), rullst_security::RateLimitError>(())
/// ```
#[derive(Debug, Clone)]
pub struct PeerRateLimiter {
    pub(super) per_peer: RateLimiter,
    pub(super) per_ipv6_48: RateLimiter,
}

impl Default for PeerRateLimiter {
    fn default() -> Self {
        Self::with_limits(PER_PEER_PER_MINUTE, DEFAULT_IPV6_48_PER_MINUTE, WINDOW)
    }
}

impl PeerRateLimiter {
    /// 120 requests per minute per IPv4 address or IPv6 /64, and 480 per
    /// IPv6 /48: the limits of [`rate_limit_middleware`] without settings.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the requests per minute that all IPv6 clients of one /48 may
    /// make together.
    ///
    /// # Errors
    /// [`RateLimitError::Ipv6PrefixCeilingOutOfRange`] outside 120 to 4,096.
    pub fn try_with_ipv6_48_per_minute(mut self, requests: u64) -> Result<Self, RateLimitError> {
        if !IPV6_48_PER_MINUTE_RANGE.contains(&requests) {
            return Err(RateLimitError::Ipv6PrefixCeilingOutOfRange(requests));
        }
        self.per_ipv6_48.max_requests = requests;
        Ok(self)
    }

    /// A limiter with the `[security]` setting `rate_limit_ipv6_48_per_minute`
    /// of `config` (default 480).
    ///
    /// # Errors
    /// [`RateLimitError::Ipv6PrefixCeilingOutOfRange`] when the setting is
    /// outside 120 to 4,096; `SecurityConfig::validate` refuses the same
    /// values, so a configuration a `Server` started with never fails here.
    pub fn from_security_config(config: &SecurityConfig) -> Result<Self, RateLimitError> {
        Self::new().try_with_ipv6_48_per_minute(config.rate_limit_ipv6_48_per_minute)
    }

    /// Requests per minute that all IPv6 clients of one /48 share.
    pub fn ipv6_48_per_minute(&self) -> u64 {
        self.per_ipv6_48.max_requests
    }

    pub(super) fn with_limits(per_peer_max: u64, per_ipv6_48_max: u64, window: Duration) -> Self {
        Self {
            per_peer: RateLimiter::new(per_peer_max, window),
            per_ipv6_48: RateLimiter::new(per_ipv6_48_max, window),
        }
    }

    /// The refusal of a request that must be refused.
    ///
    /// An IPv6 request is refused at the /48 ceiling before its /64 can take
    /// a slot of the per-peer table, but it is counted against the /48 only
    /// after its own /64 admitted it. A /64 that keeps sending past its own
    /// limit therefore spends none of the budget its neighbours share.
    ///
    /// A refusal at the /48 ceiling lasts until the /48 window ends, or the
    /// window of the client's own /64 when that budget is used up too and
    /// ends later.
    pub(super) fn check_peer(&self, ip: IpAddr) -> Result<(), Refused> {
        let peer_key = peer_rate_limit_key(ip);
        let Some(aggregate_key) = ipv6_48_prefix_key(ip) else {
            return self.per_peer.check_as(&peer_key, Charge::Count);
        };
        let at_the_ceiling = |refused: Refused| Refused {
            retry_after: refused
                .retry_after
                .map(|left| left.max(self.per_peer.exhausted_for(&peer_key))),
        };
        self.per_ipv6_48
            .check_as(&aggregate_key, Charge::Peek)
            .map_err(at_the_ceiling)?;
        self.per_peer.check_as(&peer_key, Charge::Count)?;
        self.per_ipv6_48
            .check_as(&aggregate_key, Charge::Count)
            .map_err(at_the_ceiling)
    }
}

/// `left` in whole seconds, rounded up, at least 1.
pub(super) fn whole_seconds(left: Duration) -> u64 {
    let seconds = left
        .as_secs()
        .saturating_add(u64::from(left.subsec_nanos() > 0));
    seconds.max(1)
}

/// `429`, with the whole seconds (at least 1) until the client's budget is
/// new again in `Retry-After` when the limiter knows them.
fn too_many_requests(refused: Refused) -> Response {
    let mut response = (
        StatusCode::TOO_MANY_REQUESTS,
        "Rate limit exceeded. Please try again later.",
    )
        .into_response();
    if let Some(left) = refused.retry_after {
        response
            .headers_mut()
            .insert(header::RETRY_AFTER, HeaderValue::from(whole_seconds(left)));
    }
    response
}

/// Axum middleware enforcing a fixed window rate limit: 120 requests per
/// minute for each IPv4 address or IPv6 /64 prefix of the verified socket
/// peer, plus a ceiling on the admitted requests per minute of all IPv6
/// clients of one /48, so rotating /64s within one /48 cannot exhaust the
/// 16,384-entry identity table (see [`PeerRateLimiter`]).
///
/// The ceiling is the `[security]` setting `rate_limit_ipv6_48_per_minute`
/// (120 to 4,096, default 480) of `RullstConfig::global()`, read once, at the
/// first request this middleware handles in the process. A `Server`
/// validates the setting at startup and publishes the configuration before
/// it accepts requests. Without a `Server`, publish one with
/// `RullstConfig::set_global` before the first request, or mount
/// [`peer_rate_limit_middleware`] with a [`PeerRateLimiter`]. A published
/// value outside the range was never validated: the middleware then logs an
/// error naming the setting and answers `500` to every request.
///
/// Every IPv6 client inside one /48 shares that ceiling. A /48 is the prefix
/// commonly delegated to a whole site, and an operator can number many
/// unrelated subscribers out of one, so at the default four /64s at their
/// own limit use it up and the others then receive `429` until the window
/// ends. A request its own /64 limit refuses is not counted against the /48
/// (since 13.1.0), so one client cannot use up the shared budget alone.
///
/// While either bounded table is full of unexpired windows, requests from a key
/// it does not hold fail closed.
///
/// Since 13.1.0 the `429` of a used-up budget carries `Retry-After`, the
/// whole seconds until its window ends. The refusal of a full table does not:
/// it ends when another client's window does.
pub async fn rate_limit_middleware(req: Request, next: Next) -> Response {
    static LIMITER: OnceLock<Result<PeerRateLimiter, RateLimitError>> = OnceLock::new();
    let limiter = LIMITER.get_or_init(|| {
        let limiter = PeerRateLimiter::from_security_config(&RullstConfig::global().security);
        if let Err(error) = &limiter {
            tracing::error!(
                target: "rullst::security::rate_limit",
                %error,
                "rate_limit_middleware refuses every request: invalid [security] setting"
            );
        }
        limiter
    });
    limit_peer(limiter.as_ref().ok(), req, next).await
}

/// [`rate_limit_middleware`] with an explicit limiter, for a ceiling set in
/// code or several limiters in one process. Added in 13.1.0.
///
/// ```
/// use rullst_security::{PeerRateLimiter, RateLimitError, peer_rate_limit_middleware};
///
/// fn limited(app: axum::Router) -> Result<axum::Router, RateLimitError> {
///     // Or `PeerRateLimiter::from_security_config(&config.security)?`.
///     let limiter = PeerRateLimiter::new().try_with_ipv6_48_per_minute(960)?;
///     Ok(app.layer(axum::middleware::from_fn(move |req, next| {
///         peer_rate_limit_middleware(limiter.clone(), req, next)
///     })))
/// }
/// # limited(axum::Router::new())?;
/// # Ok::<(), RateLimitError>(())
/// ```
pub async fn peer_rate_limit_middleware(
    limiter: PeerRateLimiter,
    req: Request,
    next: Next,
) -> Response {
    limit_peer(Some(&limiter), req, next).await
}

/// Refuses the request with `500` without a limiter or a verified peer
/// address, and with `429` when the limiter refuses it.
pub(super) async fn limit_peer(
    limiter: Option<&PeerRateLimiter>,
    req: Request,
    next: Next,
) -> Response {
    let Some(limiter) = limiter else {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Rate limiter is not safely configured",
        )
            .into_response();
    };
    let Some(peer_ip) = req
        .extensions()
        .get::<axum::extract::ConnectInfo<std::net::SocketAddr>>()
        .map(|connect_info| connect_info.0.ip())
    else {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Peer address unavailable; rate limiter is not safely configured",
        )
            .into_response();
    };

    match limiter.check_peer(peer_ip) {
        Ok(()) => next.run(req).await,
        Err(refused) => too_many_requests(refused),
    }
}
