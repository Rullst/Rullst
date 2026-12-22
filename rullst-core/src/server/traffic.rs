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
/// `cargo rullst dash`, mounted with them, bypass it too. Only a bare
/// request is exempt ([`is_bare`]): one that carries a body or a large head
/// takes a token like any other.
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

/// The most bytes of query string and header names and values that an
/// exempt probe or poll may carry. An orchestrator's probe, a load
/// balancer's health check and the development polls send a few hundred.
const MAX_EXEMPT_HEAD_BYTES: usize = 4096;

/// Whether `request` bypasses the server's rate limiter and Traffic Shield:
/// a bare health probe, or a bare development poll when those are mounted.
fn exempt(request: &Request, dev_reload_mounted: bool) -> bool {
    (is_health_probe(request)
        || (dev_reload_mounted
            && (super::dev_reload::is_reload_request(request)
                || super::dev_telemetry::is_telemetry_request(request))))
        && is_bare(request)
}

/// Whether `request` costs the WAF no more than a small request: a body
/// known to be empty, and at most [`MAX_EXEMPT_HEAD_BYTES`] of query string
/// and headers, the parts the WAF screens.
///
/// The body counts as empty only when it says so itself (end of stream),
/// whatever the headers claim: an HTTP/1.1 request without `Content-Length`
/// or `Transfer-Encoding`, or with `Content-Length: 0`, and an HTTP/2
/// request whose headers end the stream. A chunked body, a non-zero length
/// and an HTTP/2 stream left open are not empty, even if no byte follows.
fn is_bare(request: &Request) -> bool {
    http_body::Body::is_end_stream(request.body()) && head_bytes(request) <= MAX_EXEMPT_HEAD_BYTES
}

/// The bytes of `request`'s query string and header names and values.
fn head_bytes(request: &Request) -> usize {
    let query = request.uri().query().map_or(0, str::len);
    request
        .headers()
        .iter()
        .fold(query, |total, (name, value)| {
            total
                .saturating_add(name.as_str().len())
                .saturating_add(value.len())
        })
}

/// `Server`'s Traffic Shield and rate limiter where `[app] behavior = "13.1"`
/// places them: inside the security baseline, before the WAF screens the
/// request and CSRF reads its body.
///
/// A request that [`exempt`] names bypasses both. Any other is admitted
/// through the shield first, which counts it as active until its response
/// (or its future dropped) ends it, then takes a token of the limiter; a
/// request either refuses has nothing of its head screened or its body read.
#[derive(Clone)]
pub(crate) struct BaselineAdmission {
    shield: Option<TrafficShield>,
    limiter: Option<RateLimiter>,
    dev_reload_mounted: bool,
}

impl BaselineAdmission {
    /// `next` for `request` if the shield and the limiter admit it, else
    /// the refusal of the first that does not.
    pub(crate) async fn run(&self, request: Request, next: impl crate::security::Run) -> Response {
        if exempt(&request, self.dev_reload_mounted) {
            return next.run(request).await;
        }
        let _active = match &self.shield {
            Some(shield) => match crate::resilience::admit_through_shield(shield).await {
                Ok(active) => Some(active),
                Err(refusal) => return refusal.response(),
            },
            None => None,
        };
        if let Some(refusal) = self
            .limiter
            .as_ref()
            .and_then(|limiter| limiter.refusal(&request))
        {
            return refusal;
        }
        next.run(request).await
    }
}

/// Where `Server` mounts its Traffic Shield and rate limiter: under
/// `[app] behavior = "13.1"` inside the security baseline, before the WAF and
/// CSRF read a request (the third value), and under `"13.0"` after the
/// baseline and lifecycle admission, the limiter inside the shield (the
/// first two values), as 13.0.0 did.
pub(crate) fn place_traffic_controls(
    limiter: Option<RateLimiter>,
    shield: Option<TrafficShield>,
    behavior: BehaviorVersion,
    dev_reload_mounted: bool,
) -> (
    Option<RateLimiter>,
    Option<TrafficShield>,
    Option<BaselineAdmission>,
) {
    if !behavior.admits_before_request_checks() || (limiter.is_none() && shield.is_none()) {
        return (limiter, shield, None);
    }
    (
        None,
        None,
        Some(BaselineAdmission {
            shield,
            limiter,
            dev_reload_mounted,
        }),
    )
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

    #[tokio::test]
    async fn behavior_13_1_moves_the_shield_and_limiter_into_the_baseline() {
        let limiter = || Some(RateLimiter::new(RateLimitConfig::per_hour(1.0)));
        let shield = || {
            Some(TrafficShield::new(
                TrafficShieldConfig::new().with_db_probe(false),
            ))
        };
        let (inner_limiter, inner_shield, baseline) =
            place_traffic_controls(limiter(), shield(), BehaviorVersion::V13_0, false);
        assert!(inner_limiter.is_some() && inner_shield.is_some() && baseline.is_none());
        for (limiter, shield) in [(limiter(), shield()), (limiter(), None), (None, shield())] {
            let expected = (limiter.is_some(), shield.is_some());
            let (inner_limiter, inner_shield, baseline) =
                place_traffic_controls(limiter, shield, BehaviorVersion::V13_1, true);
            assert!(inner_limiter.is_none() && inner_shield.is_none());
            let baseline = baseline.unwrap();
            assert!(baseline.dev_reload_mounted);
            assert_eq!(
                (baseline.limiter.is_some(), baseline.shield.is_some()),
                expected
            );
            if let Some(shield) = baseline.shield {
                shield.shutdown();
            }
        }
        for behavior in [BehaviorVersion::V13_0, BehaviorVersion::V13_1] {
            let (inner_limiter, inner_shield, baseline) =
                place_traffic_controls(None, None, behavior, false);
            assert!(inner_limiter.is_none() && inner_shield.is_none() && baseline.is_none());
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

    fn probe(body: axum::body::Body, query: &str, header_bytes: usize) -> Request {
        let mut request = axum::http::Request::get(format!("/health{query}"))
            .body(body)
            .unwrap();
        if header_bytes > 0 {
            request.headers_mut().insert(
                "x-pad",
                axum::http::HeaderValue::from_str(&"a".repeat(header_bytes)).unwrap(),
            );
        }
        request
    }

    #[test]
    fn only_a_bare_probe_is_exempt() {
        use axum::body::Body;
        assert!(exempt(&probe(Body::empty(), "", 0), false));
        assert!(exempt(&probe(Body::from(""), "?full=1", 0), false));
        // A body, even a short one, takes a token.
        assert!(!exempt(&probe(Body::from("x"), "", 0), false));
        // So does a head over 4 KiB: `x-pad` and its value, or the query.
        let name = "x-pad".len();
        assert!(exempt(
            &probe(Body::empty(), "", MAX_EXEMPT_HEAD_BYTES - name),
            false
        ));
        assert!(!exempt(
            &probe(Body::empty(), "", MAX_EXEMPT_HEAD_BYTES - name + 1),
            false
        ));
        let query = format!("?{}", "q".repeat(MAX_EXEMPT_HEAD_BYTES));
        assert!(exempt(&probe(Body::empty(), &query, 0), false));
        let query = format!("?{}", "q".repeat(MAX_EXEMPT_HEAD_BYTES + 1));
        assert!(!exempt(&probe(Body::empty(), &query, 0), false));
        assert_eq!(head_bytes(&probe(Body::empty(), "?ab", 3)), 2 + name + 3);
        // The development polls follow the same rule.
        let poll = |body| {
            axum::http::Request::get("/_rullst/dev-telemetry")
                .body(body)
                .unwrap()
        };
        assert!(exempt(&poll(Body::empty()), true));
        assert!(!exempt(&poll(Body::from("x")), true));
        assert!(!exempt(&poll(Body::empty()), false));
    }

    #[tokio::test]
    async fn a_probe_with_a_body_takes_a_token_and_can_be_shed() {
        let limiter = RateLimiter::new(RateLimitConfig::per_hour(1.0));
        let router = apply_traffic_controls(application(), Some(limiter), None, false);
        assert_eq!(status(&router, Method::GET, "/work").await, StatusCode::OK);
        let with_body = |router: &axum::Router| {
            router.clone().oneshot(
                axum::http::Request::get("/health")
                    .body(axum::body::Body::from("x"))
                    .unwrap(),
            )
        };
        assert_eq!(
            with_body(&router).await.unwrap().status(),
            StatusCode::TOO_MANY_REQUESTS
        );
        assert_eq!(
            status(&router, Method::GET, "/health").await,
            StatusCode::OK
        );

        let shield = TrafficShield::new(
            TrafficShieldConfig::new()
                .with_db_probe(false)
                .with_max_active_requests(0),
        );
        let router = apply_traffic_controls(application(), None, Some(shield.clone()), false);
        assert_eq!(
            with_body(&router).await.unwrap().status(),
            StatusCode::SERVICE_UNAVAILABLE
        );
        assert_eq!(
            status(&router, Method::GET, "/health").await,
            StatusCode::OK
        );
        shield.shutdown();
    }
}
