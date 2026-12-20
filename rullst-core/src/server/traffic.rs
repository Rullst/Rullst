//! Server-level rate limiting and Traffic Shield composition.

use crate::config::BehaviorVersion;
use crate::lifecycle::is_health_probe;
use crate::resilience::{RateLimiter, TrafficShield};
use axum::extract::Request;
use axum::middleware::Next;
use axum::response::Response;

/// `Server::rate_limit`'s limiter and the requests it never counts.
///
/// Exact `GET`/`HEAD /health` and `/ready` probes bypass it, like lifecycle
/// admission: an exhausted bucket must not make the process-only liveness
/// probe fail and trigger orchestrator restarts. When `dev_reload_mounted`,
/// the development reload script, its generation poll (every open page
/// polls twice a second) and the development telemetry poll of
/// `cargo rullst dash`, mounted with them, bypass it too.
#[derive(Clone)]
pub(crate) struct ServerRateLimit {
    limiter: RateLimiter,
    dev_reload_mounted: bool,
}

impl ServerRateLimit {
    pub(crate) fn new(limiter: RateLimiter, dev_reload_mounted: bool) -> Self {
        Self {
            limiter,
            dev_reload_mounted,
        }
    }

    /// The limiter's `429` for `request`, or `None` when the request is
    /// exempt or takes a token.
    pub(crate) fn refusal(&self, request: &Request) -> Option<Response> {
        if exempt(request, self.dev_reload_mounted) {
            return None;
        }
        self.limiter.refusal(request)
    }
}

/// Whether `request` bypasses the server's rate limiter and Traffic Shield.
fn exempt(request: &Request, dev_reload_mounted: bool) -> bool {
    is_health_probe(request)
        || (dev_reload_mounted
            && (super::dev_reload::is_reload_request(request)
                || super::dev_telemetry::is_telemetry_request(request)))
}

/// Where `Server` mounts its rate limiter: under `[app] behavior = "13.1"`
/// inside the security baseline, before the WAF and CSRF read a body (the
/// second value), and under `"13.0"` inside Traffic Shield, after the
/// baseline (the first value), as 13.0.0 did.
pub(crate) fn place_rate_limit(
    limiter: Option<RateLimiter>,
    behavior: BehaviorVersion,
    dev_reload_mounted: bool,
) -> (Option<RateLimiter>, Option<ServerRateLimit>) {
    match limiter {
        Some(limiter) if behavior.rate_limits_before_request_checks() => (
            None,
            Some(ServerRateLimit::new(limiter, dev_reload_mounted)),
        ),
        limiter => (limiter, None),
    }
}

/// Layers the optional rate limiter and Traffic Shield around `router`.
///
/// Both exempt the requests [`ServerRateLimit`] names. The limiter stays
/// inside the shield, preserving the previous layer order.
pub(crate) fn apply_traffic_controls(
    mut router: axum::Router,
    limiter: Option<RateLimiter>,
    shield: Option<TrafficShield>,
    dev_reload_mounted: bool,
) -> axum::Router {
    if let Some(limiter) = limiter {
        let limit = ServerRateLimit::new(limiter, dev_reload_mounted);
        router = router.layer(axum::middleware::from_fn(
            move |request: Request, next: Next| {
                let refusal = limit.refusal(&request);
                async move {
                    match refusal {
                        Some(refusal) => refusal,
                        None => next.run(request).await,
                    }
                }
            },
        ));
    }
    if let Some(shield) = shield {
        router = router.layer(axum::middleware::from_fn(
            move |request: Request, next: Next| {
                let shield = shield.clone();
                async move {
                    if exempt(&request, dev_reload_mounted) {
                        next.run(request).await
                    } else {
                        crate::resilience::backpressure_middleware(shield, request, next).await
                    }
                }
            },
        ));
    }
    router
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::resilience::{RateLimitConfig, TrafficShieldConfig};
    use axum::http::{Method, StatusCode};
    use tower::ServiceExt;

    fn application() -> axum::Router {
        axum::Router::new()
            .route("/health", axum::routing::get(|| async { "live" }))
            .route("/ready", axum::routing::get(|| async { "ready" }))
            .route("/work", axum::routing::get(|| async { "work" }))
    }

    async fn status(router: &axum::Router, method: Method, uri: &str) -> StatusCode {
        router
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method(method)
                    .uri(uri)
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap()
            .status()
    }

    #[tokio::test]
    async fn a_critical_shield_sheds_application_requests_but_not_health_probes() {
        // Zero admitted requests keeps the shield permanently critical.
        let shield = TrafficShield::new(
            TrafficShieldConfig::new()
                .with_db_probe(false)
                .with_max_active_requests(0),
        );
        let router = apply_traffic_controls(application(), None, Some(shield.clone()), false);

        assert_eq!(
            status(&router, Method::GET, "/work").await,
            StatusCode::SERVICE_UNAVAILABLE
        );
        for _ in 0..3 {
            assert_eq!(
                status(&router, Method::GET, "/health").await,
                StatusCode::OK
            );
            assert_eq!(
                status(&router, Method::HEAD, "/health").await,
                StatusCode::OK
            );
            assert_eq!(status(&router, Method::GET, "/ready").await, StatusCode::OK);
        }
        // Only exact GET/HEAD probe paths are exempt.
        assert_eq!(
            status(&router, Method::GET, "/health/details").await,
            StatusCode::SERVICE_UNAVAILABLE
        );
        assert_eq!(
            status(&router, Method::POST, "/health").await,
            StatusCode::SERVICE_UNAVAILABLE
        );
        shield.shutdown();
    }

    #[tokio::test]
    async fn an_exhausted_rate_limit_bucket_still_admits_health_probes() {
        let limiter = RateLimiter::new(RateLimitConfig::per_hour(1.0));
        let router = apply_traffic_controls(application(), Some(limiter), None, false);

        assert_eq!(status(&router, Method::GET, "/work").await, StatusCode::OK);
        assert_eq!(
            status(&router, Method::GET, "/work").await,
            StatusCode::TOO_MANY_REQUESTS
        );
        for _ in 0..3 {
            assert_eq!(
                status(&router, Method::GET, "/health").await,
                StatusCode::OK
            );
            assert_eq!(status(&router, Method::GET, "/ready").await, StatusCode::OK);
        }
    }

    #[tokio::test]
    async fn development_reload_polls_bypass_the_limiter_only_when_mounted() {
        let application = || {
            application()
                .route(
                    "/_rullst/dev-generation",
                    axum::routing::get(|| async { "generation" }),
                )
                .route(
                    "/_rullst/dev-reload.js",
                    axum::routing::get(|| async { "script" }),
                )
                .route(
                    "/_rullst/dev-telemetry",
                    axum::routing::get(|| async { "telemetry" }),
                )
        };
        let limiter = RateLimiter::new(RateLimitConfig::per_hour(1.0));
        let mounted = apply_traffic_controls(application(), Some(limiter), None, true);
        assert_eq!(status(&mounted, Method::GET, "/work").await, StatusCode::OK);
        for _ in 0..3 {
            assert_eq!(
                status(&mounted, Method::GET, "/_rullst/dev-generation").await,
                StatusCode::OK
            );
            assert_eq!(
                status(&mounted, Method::GET, "/_rullst/dev-reload.js").await,
                StatusCode::OK
            );
            assert_eq!(
                status(&mounted, Method::GET, "/_rullst/dev-telemetry").await,
                StatusCode::OK
            );
        }
        assert_eq!(
            status(&mounted, Method::GET, "/work").await,
            StatusCode::TOO_MANY_REQUESTS
        );

        let limiter = RateLimiter::new(RateLimitConfig::per_hour(1.0));
        let unmounted = apply_traffic_controls(application(), Some(limiter), None, false);
        assert_eq!(
            status(&unmounted, Method::GET, "/_rullst/dev-generation").await,
            StatusCode::OK
        );
        assert_eq!(
            status(&unmounted, Method::GET, "/_rullst/dev-generation").await,
            StatusCode::TOO_MANY_REQUESTS
        );
    }

    #[test]
    fn behavior_13_1_moves_the_limiter_into_the_baseline() {
        let limiter = || Some(RateLimiter::new(RateLimitConfig::per_hour(1.0)));
        let (inner, baseline) = place_rate_limit(limiter(), BehaviorVersion::V13_0, false);
        assert!(inner.is_some() && baseline.is_none());
        let (inner, baseline) = place_rate_limit(limiter(), BehaviorVersion::V13_1, true);
        assert!(inner.is_none());
        assert!(baseline.is_some_and(|limit| limit.dev_reload_mounted));
        for behavior in [BehaviorVersion::V13_0, BehaviorVersion::V13_1] {
            let (inner, baseline) = place_rate_limit(None, behavior, false);
            assert!(inner.is_none() && baseline.is_none());
        }
    }

    #[test]
    fn the_baseline_limiter_exempts_what_the_layer_exempts() {
        let request = |method: Method, uri: &str| {
            axum::http::Request::builder()
                .method(method)
                .uri(uri)
                .body(axum::body::Body::empty())
                .unwrap()
        };
        for mounted in [false, true] {
            let limit =
                ServerRateLimit::new(RateLimiter::new(RateLimitConfig::per_hour(1.0)), mounted);
            assert!(limit.refusal(&request(Method::GET, "/work")).is_none());
            let refused = limit.refusal(&request(Method::GET, "/work")).unwrap();
            assert_eq!(refused.status(), StatusCode::TOO_MANY_REQUESTS);
            for _ in 0..3 {
                assert!(limit.refusal(&request(Method::GET, "/health")).is_none());
                assert!(limit.refusal(&request(Method::HEAD, "/ready")).is_none());
            }
            assert!(limit.refusal(&request(Method::POST, "/health")).is_some());
            for poll in ["/_rullst/dev-generation", "/_rullst/dev-telemetry"] {
                assert_eq!(
                    limit.refusal(&request(Method::GET, poll)).is_none(),
                    mounted,
                    "{poll}"
                );
            }
        }
    }
}
