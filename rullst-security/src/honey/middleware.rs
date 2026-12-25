use super::bans::{BanList, registry};
use crate::error::SecurityError;
use axum::{
    body::Body,
    extract::ConnectInfo,
    http::{HeaderMap, Request, Response, StatusCode, header},
    response::IntoResponse,
};
use std::collections::HashSet;
use std::future::Future;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};
use tower::{Layer, Service};

/// Default lifetime of a honeypot peer ban.
pub const DEFAULT_HONEYPOT_BAN_TTL: Duration = Duration::from_secs(15 * 60);
/// Default upper bound for concurrently tracked banned peers.
pub const DEFAULT_MAX_HONEYPOT_BANS: usize = 100_000;
/// Upper bound for configured exact trap paths.
pub const MAX_HONEYPOT_TRAP_PATHS: usize = 1_024;

/// Shared honeypot configuration and bounded, expiring peer bans.
///
/// A ban covers the peer's IPv4 address or, for IPv6, its /64, the prefix
/// one host or subscriber usually holds, so rotating addresses inside it does
/// not avoid the ban. An IPv4-mapped IPv6 address counts as its IPv4 address.
///
/// A request lookup touches only its own peer entry. Expired bans are pruned in
/// expiry order when a ban is added or counted, and at capacity the ban that
/// expires soonest is evicted, so neither path scans every retained ban.
#[derive(Clone, Debug)]
pub struct HoneypotState {
    banned_ips: Arc<Mutex<BanList>>,
    trap_paths: Arc<Vec<String>>,
    ban_ttl: Duration,
    max_bans: usize,
}

impl Default for HoneypotState {
    fn default() -> Self {
        Self::new(vec![
            "/.env".to_string(),
            "/.env.local".to_string(),
            "/.env.production".to_string(),
            "/.git/config".to_string(),
            "/.aws/credentials".to_string(),
            "/.vscode/sftp.json".to_string(),
            "/.ds_store".to_string(),
            "/admin.php".to_string(),
            "/wp-login.php".to_string(),
            "/wp-admin/".to_string(),
            "/phpmyadmin/".to_string(),
            "/config.json".to_string(),
            "/setup.php".to_string(),
            "/xmlrpc.php".to_string(),
            "/actuator/health".to_string(),
            "/console".to_string(),
            "/api/v1/debug".to_string(),
            "/swagger-ui.html".to_string(),
            "/database.sqlite".to_string(),
            "/backup.sql".to_string(),
            "/server-status".to_string(),
            "/docker-compose.yml".to_string(),
        ])
    }
}

impl HoneypotState {
    /// Compatibility constructor using bounded, expiring defaults.
    ///
    /// Invalid paths are ignored and excess paths are truncated. Use [`Self::try_with_limits`]
    /// when configuration errors must abort application startup.
    pub fn new(trap_paths: Vec<String>) -> Self {
        let trap_paths = canonical_trap_paths(trap_paths)
            .into_iter()
            .take(MAX_HONEYPOT_TRAP_PATHS)
            .collect();
        Self::new_inner(
            trap_paths,
            DEFAULT_HONEYPOT_BAN_TTL,
            DEFAULT_MAX_HONEYPOT_BANS,
        )
    }

    /// Creates a honeypot state with explicit ban lifetime and cardinality limits.
    ///
    /// A `ban_ttl` longer than the monotonic clock can represent, such as
    /// `Duration::MAX` for a "permanent" ban, is shortened to the furthest
    /// deadline the clock can hold, so the ban is still enforced.
    pub fn try_with_limits(
        trap_paths: Vec<String>,
        ban_ttl: Duration,
        max_bans: usize,
    ) -> Result<Self, SecurityError> {
        if ban_ttl.is_zero() {
            return Err(SecurityError::General(
                "honeypot ban TTL must be greater than zero".to_string(),
            ));
        }
        if max_bans == 0 {
            return Err(SecurityError::General(
                "honeypot maximum ban cardinality must be greater than zero".to_string(),
            ));
        }
        if trap_paths.iter().any(|path| !is_valid_trap_path(path)) {
            return Err(SecurityError::General(
                "honeypot trap paths must be absolute paths without queries, fragments, or control characters"
                    .to_string(),
            ));
        }

        let paths = canonical_trap_paths(trap_paths);
        if paths.len() > MAX_HONEYPOT_TRAP_PATHS {
            return Err(SecurityError::General(format!(
                "honeypot accepts at most {MAX_HONEYPOT_TRAP_PATHS} trap paths"
            )));
        }
        if paths.is_empty() {
            return Err(SecurityError::General(
                "honeypot requires at least one valid absolute trap path".to_string(),
            ));
        }

        Ok(Self::new_inner(paths, ban_ttl, max_bans))
    }

    fn new_inner(trap_paths: Vec<String>, ban_ttl: Duration, max_bans: usize) -> Self {
        Self {
            banned_ips: registry::new_list(),
            trap_paths: Arc::new(trap_paths),
            ban_ttl,
            max_bans,
        }
    }

    /// Whether `ip`, or another address of its IPv6 /64, has an active ban.
    pub fn is_banned(&self, ip: &str) -> bool {
        let Ok(ip) = ip.parse::<IpAddr>() else {
            return false;
        };
        self.is_peer_banned(ip)
    }

    fn is_peer_banned(&self, ip: IpAddr) -> bool {
        let Ok(mut bans) = self.banned_ips.lock() else {
            // A poisoned security state must not silently allow requests.
            return true;
        };
        bans.is_banned(ban_key(ip), Instant::now())
    }

    /// Bans `ip` (for IPv6, its /64) for the configured lifetime. A value
    /// that is not an IP address is ignored.
    pub fn ban_ip(&self, ip: String) {
        if let Ok(ip) = ip.parse::<IpAddr>() {
            let _ = self.ban_peer(ip);
        }
    }

    /// Ends the ban that covers `ip` before it expires and returns whether
    /// one was active (since 13.1).
    ///
    /// A ban of an IPv6 address covers its /64, so this lifts it for the
    /// whole /64. The matching records in the process-wide
    /// [`SecurityStore`](crate::telemetry::SecurityStore), which the
    /// dashboards list, are removed too, unless another state of this process
    /// still bans the peer. Clones of this state share its bans:
    /// keep one to call this from an administrator-only route. The peer is
    /// banned again if it requests another trap path. Another process, or a
    /// layer built from another state, keeps its own bans.
    pub fn unban_ip(&self, ip: &str) -> bool {
        let Ok(ip) = ip.parse::<IpAddr>() else {
            return false;
        };
        let lifted = match self.banned_ips.lock() {
            Ok(mut bans) => bans.remove(ban_key(ip), Instant::now()),
            // A poisoned state refuses every peer until a restart.
            Err(_) => return false,
        };
        if lifted {
            // Another state of this process may still refuse the peer.
            if !registry::any_bans(ban_key(ip)) {
                crate::telemetry::SecurityStore::global().forget_ban(&ip.to_string());
            }
            tracing::info!(target: "rullst_security::honey", ban_covers = %ban_range(ip), "Honeypot ban lifted");
        }
        lifted
    }

    /// Bans `ip` and returns the lifetime actually stored, or `None` when no
    /// ban could be recorded.
    fn ban_peer(&self, ip: IpAddr) -> Option<Duration> {
        let now = Instant::now();
        let expires_at = crate::login_guard::saturating_deadline(now, self.ban_ttl);
        let Ok(mut bans) = self.banned_ips.lock() else {
            return None;
        };
        bans.prune_expired(now);
        bans.insert(ban_key(ip), expires_at, self.max_bans);
        Some(expires_at.saturating_duration_since(now))
    }

    /// Matches only a complete configured URI path; substrings and prefixes are not traps.
    pub fn is_trap(&self, path: &str) -> bool {
        self.matched_trap(path).is_some()
    }

    /// Returns the configured trap path that `path` matches in any ASCII case.
    /// Telemetry is keyed by this canonical path, so case variants of one trap
    /// share a single route counter.
    fn matched_trap(&self, path: &str) -> Option<&str> {
        self.trap_paths
            .iter()
            .find(|trap| trap.eq_ignore_ascii_case(path))
            .map(String::as_str)
    }

    pub fn banned_count(&self) -> usize {
        let Ok(mut bans) = self.banned_ips.lock() else {
            return self.max_bans;
        };
        bans.prune_expired(Instant::now());
        bans.len()
    }
}

/// The address a ban is stored under: an IPv4 address as is, also when it
/// arrives IPv4-mapped (`::ffff:0:0/96`), IPv4-translated (`::ffff:0:0:0/96`)
/// or under the well-known NAT64 prefix (`64:ff9b::/96`), where each IPv4
/// client has its own address; any other IPv6 address as its /64.
fn ban_key(ip: IpAddr) -> IpAddr {
    match ip.to_canonical() {
        IpAddr::V4(v4) => IpAddr::V4(v4),
        IpAddr::V6(v6) => match v6.segments() {
            [0x64, 0xff9b, 0, 0, 0, 0, ..] | [0, 0, 0, 0, 0xffff, 0, ..] => {
                let [.., a, b, c, d] = v6.octets();
                IpAddr::V4(Ipv4Addr::new(a, b, c, d))
            }
            _ => {
                let prefix = u128::from(v6) & !(u128::from(u64::MAX));
                IpAddr::V6(Ipv6Addr::from(prefix))
            }
        },
    }
}

/// The addresses a ban of `ip` refuses, as text: the IPv4 address, or the
/// IPv6 /64 (`2001:db8:1:2::/64`).
fn ban_range(ip: IpAddr) -> String {
    match ban_key(ip) {
        IpAddr::V4(v4) => v4.to_string(),
        IpAddr::V6(prefix) => format!("{prefix}/64"),
    }
}

fn canonical_trap_paths(paths: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    paths
        .into_iter()
        .filter(|path| is_valid_trap_path(path))
        .filter(|path| seen.insert(path.to_ascii_lowercase()))
        .collect()
}

fn is_valid_trap_path(path: &str) -> bool {
    path.starts_with('/')
        && path.len() <= 2_048
        && !path.contains('?')
        && !path.contains('#')
        && !path.chars().any(char::is_control)
}

/// Whether the request shows that a web page initiated it.
///
/// Browsers label every request they send to a potentially trustworthy origin
/// with `Sec-Fetch-Site`: `none` for a user-typed URL or bookmark, and
/// `same-origin`, `same-site` or `cross-site` when a document started the
/// load, such as an `<img>` on another site, Markdown in user content or a
/// scripted navigation. Browsers without fetch metadata still name the
/// initiating page in `Origin` or `Referer`. A page can make its visitors'
/// browsers request a trap path, so such a hit must not ban the visitor's
/// address. The headers are client-controlled: a scanner that sends them
/// avoids the ban, but not the refusal.
fn is_page_initiated(headers: &HeaderMap) -> bool {
    match headers.get("sec-fetch-site") {
        Some(site) => ["same-origin", "same-site", "cross-site"]
            .iter()
            .any(|initiator| site.as_bytes().eq_ignore_ascii_case(initiator.as_bytes())),
        None => headers.contains_key(header::ORIGIN) || headers.contains_key(header::REFERER),
    }
}

/// Whether the request is a navigation the person at the browser started:
/// a link opened from a mail client, a chat application, a document or a QR
/// code, an address typed into the browser or a bookmark.
///
/// Browsers mark such a load with `Sec-Fetch-Mode: navigate` and
/// `Sec-Fetch-User: ?1`. Anyone can send a trap URL as a link, so opening it
/// must not ban the person's address, or everyone behind their NAT. Both
/// headers are client-controlled, like those [`is_page_initiated`] reads: a
/// scanner that sends them avoids the ban, but not the refusal, and a
/// scanner that drives a real browser sends them by itself.
fn is_user_navigation(headers: &HeaderMap) -> bool {
    let has = |name: &str, expected: &str| {
        headers
            .get(name)
            .is_some_and(|value| value.as_bytes().eq_ignore_ascii_case(expected.as_bytes()))
    };
    has("sec-fetch-mode", "navigate") && has("sec-fetch-user", "?1")
}

/// Refuses trap paths and bans the peers that request them; see
/// [the module](crate::honey).
///
/// Trap paths match no route, so the router needs a fallback of its own
/// **before** this layer when `rullst::Server` serves it from a project with a
/// `static/` directory. Without one, unmatched paths never reach the layer:
/// `/.env` gets a plain `404` and nobody is banned. Since 13.1.0 `Server`
/// names one trap path that its router leaves to the `/static` files in a
/// start-up warning. It does not know which router or routes this layer
/// wraps, so it does not notice a fallback or a route added after the layer.
///
/// ```rust,ignore
/// let app = routes
///     .fallback(|| async { StatusCode::NOT_FOUND })
///     .layer(HoneypotLayer::new(HoneypotState::default()));
/// ```
#[derive(Clone)]
pub struct HoneypotLayer {
    state: HoneypotState,
}

impl HoneypotLayer {
    pub fn new(state: HoneypotState) -> Self {
        Self { state }
    }
}

impl<S> Layer<S> for HoneypotLayer {
    type Service = HoneypotService<S>;

    fn layer(&self, inner: S) -> Self::Service {
        rullst_core::security::note_honeypot_layer(&self.state.trap_paths);
        HoneypotService {
            inner,
            state: self.state.clone(),
        }
    }
}

#[derive(Clone)]
pub struct HoneypotService<S> {
    inner: S,
    state: HoneypotState,
}

impl<S> Service<Request<Body>> for HoneypotService<S>
where
    S: Service<Request<Body>, Response = Response<Body>> + Send + 'static,
    S::Future: Send + 'static,
{
    type Response = Response<Body>;
    type Error = S::Error;
    type Future = Pin<Box<dyn Future<Output = Result<Self::Response, Self::Error>> + Send>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, req: Request<Body>) -> Self::Future {
        // ConnectInfo is created from the accepted socket. Untrusted forwarding headers are never
        // used as an enforcement identity.
        let peer_ip = req
            .extensions()
            .get::<ConnectInfo<SocketAddr>>()
            .map(|connection| connection.0.ip());

        if peer_ip.is_some_and(|ip| self.state.is_peer_banned(ip)) {
            let response = (
                StatusCode::FORBIDDEN,
                "Access Denied: IP Banned by Rullst Honey",
            )
                .into_response();
            return Box::pin(async move { Ok(response) });
        }

        let path = req.uri().path();
        if let Some(trap) = self.state.matched_trap(path).map(str::to_owned) {
            let client_ip = peer_ip
                .map(|ip| ip.to_string())
                .unwrap_or_else(|| "unknown".to_string());
            // Refuse every trap hit, but ban only a direct request: a page
            // can make any visitor's browser load a trap URL, and a link can
            // make any person open one.
            let page_initiated = is_page_initiated(req.headers());
            let user_navigation = is_user_navigation(req.headers());
            let telemetry = crate::telemetry::SecurityStore::global();
            // Telemetry reports a ban only when one was actually stored.
            let stored_ban = if page_initiated || user_navigation {
                None
            } else {
                peer_ip.and_then(|ip| self.state.ban_peer(ip))
            };
            match stored_ban {
                Some(ban_ttl) => {
                    telemetry.record_honeypot_trap_with_ttl(&client_ip, &trap, ban_ttl)
                }
                None => telemetry.record_honeypot_observation(&client_ip, &trap),
            }
            // The addresses the stored ban refuses, when one was stored.
            let ban_covers = stored_ban.and(peer_ip).map(ban_range).unwrap_or_default();
            tracing::warn!(target: "rullst_security::honey", ip = %client_ip, path = %path, trap = %trap, page_initiated, user_navigation, ban_covers = %ban_covers, "Honeypot trap triggered");
            let response = (
                StatusCode::FORBIDDEN,
                "Access Denied: Honeypot Trap Triggered",
            )
                .into_response();
            return Box::pin(async move { Ok(response) });
        }

        let future = self.inner.call(req);
        Box::pin(future)
    }
}

#[cfg(test)]
mod navigation_tests;
#[cfg(test)]
mod prefix_tests;
#[cfg(test)]
mod tests;
