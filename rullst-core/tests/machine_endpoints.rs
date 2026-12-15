use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode},
    routing::{post, put},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use rullst_core::{
    config::{Environment, SecurityConfig},
    security::{
        MachineAuthentication, MachineEndpoint, MachineEndpointError, MachineEndpointPolicy,
        MachineRequestVerifier, apply_security_baseline_with_machine_endpoints,
    },
};
use tower::ServiceExt;

const TOKEN: &str = "test_machine_0123456789_ABCDEFGHIJKLMNOPQRSTUVWXYZ";

fn policy() -> MachineEndpointPolicy {
    MachineEndpointPolicy::new(vec![
        MachineEndpoint::bearer(Method::POST, "/billing/reconcile", TOKEN).unwrap(),
    ])
    .unwrap()
}

fn app() -> Router {
    let app = Router::new()
        .route(
            "/billing/reconcile",
            post(|| async { StatusCode::NO_CONTENT }),
        )
        .route(
            "/billing/reconcile/sibling",
            post(|| async { StatusCode::NO_CONTENT }),
        )
        .route("/browser", post(|| async { StatusCode::NO_CONTENT }));
    apply_security_baseline_with_machine_endpoints(
        app,
        SecurityConfig::default(),
        Environment::Production,
        policy(),
    )
    .unwrap()
}

#[tokio::test]
async fn exact_bearer_route_requires_authentication_and_preserves_baseline() {
    for (path, token, expected) in [
        ("/billing/reconcile", Some(TOKEN), StatusCode::NO_CONTENT),
        ("/billing/reconcile", None, StatusCode::UNAUTHORIZED),
        (
            "/billing/reconcile",
            Some("wrong_credential_0123456789_ABCDEFGHIJKLMNOPQRSTUVWXYZ"),
            StatusCode::UNAUTHORIZED,
        ),
        (
            "/billing/reconcile/sibling",
            Some(TOKEN),
            StatusCode::FORBIDDEN,
        ),
        ("/browser", Some(TOKEN), StatusCode::FORBIDDEN),
    ] {
        let mut request = Request::builder().method("POST").uri(path);
        if let Some(token) = token {
            request = request.header("Authorization", format!("Bearer {token}"));
        }
        let response = app()
            .oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), expected, "{path}");
        assert!(response.headers().contains_key("x-content-type-options"));
    }
    for (name, value) in [
        ("Cookie", "session=anything"),
        ("Origin", "https://app.example"),
        ("Sec-Fetch-Site", "same-origin"),
    ] {
        let response = app()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/billing/reconcile")
                    .header("Authorization", format!("Bearer {TOKEN}"))
                    .header(name, value)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }
    let response = app()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/billing/reconcile")
                .header("Authorization", format!("Bearer {TOKEN}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn machine_auth_keeps_waf_body_bounds_and_browser_csrf() {
    let blocked = app()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/billing/reconcile")
                .header("Authorization", format!("Bearer {TOKEN}"))
                .header("Content-Type", "application/json")
                .body(Body::from(r#"{"input":"<script>alert(1)</script>"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(blocked.status(), StatusCode::FORBIDDEN);
    let large = app()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/billing/reconcile")
                .header("Authorization", format!("Bearer {TOKEN}"))
                .body(Body::from(vec![b'a'; 1024 * 1024 + 1]))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(large.status(), StatusCode::PAYLOAD_TOO_LARGE);
    let browser = app()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/browser")
                .header("Cookie", "rullst_csrf=matching_token")
                .header("X-CSRF-Token", "matching_token")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(browser.status(), StatusCode::NO_CONTENT);
}

struct Reject;
#[async_trait::async_trait]
impl MachineRequestVerifier for Reject {
    async fn verify(
        &self,
        _: axum::extract::Request,
    ) -> Result<axum::extract::Request, MachineEndpointError> {
        Err(MachineEndpointError::Unauthorized)
    }
}

#[tokio::test]
async fn typed_webhook_does_not_skip_provider_verification() {
    let policy = MachineEndpointPolicy::new(vec![
        MachineEndpoint::signed_webhook(Method::POST, "/webhook", Reject).unwrap(),
    ])
    .unwrap();
    let app = apply_security_baseline_with_machine_endpoints(
        Router::new().route("/webhook", post(|| async { StatusCode::NO_CONTENT })),
        SecurityConfig::default(),
        Environment::Production,
        policy,
    )
    .unwrap();
    let result = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/webhook")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(result.status(), StatusCode::UNAUTHORIZED);
}

#[test]
fn policy_rejects_wildcards_duplicates_and_weak_credentials() {
    for path in [
        "/billing/*",
        "/{id}",
        "/a/../b",
        "/a//b",
        "/a%2fb",
        "relative",
    ] {
        assert!(MachineEndpoint::bearer(Method::POST, path, TOKEN).is_err());
    }
    assert!(MachineEndpoint::bearer(Method::GET, "/machine", TOKEN).is_err());
    assert!(MachineEndpoint::bearer(Method::POST, "/machine", "short").is_err());
    // Weak secrets fail at construction, including long low-diversity ones.
    for weak in ["a".repeat(32), "abcd".repeat(8), "0123456".repeat(5)] {
        assert!(matches!(
            MachineEndpoint::bearer(Method::POST, "/machine", weak),
            Err(MachineEndpointError::InvalidCredential)
        ));
    }
    assert!(
        MachineEndpoint::bearer(Method::POST, "/machine", "0123456789abcdef".repeat(2)).is_ok()
    );
    assert!(
        MachineEndpointPolicy::new(vec![
            MachineEndpoint::bearer(Method::POST, "/machine", TOKEN).unwrap(),
            MachineEndpoint::bearer(Method::POST, "/machine", TOKEN).unwrap(),
        ])
        .is_err()
    );
    assert!(
        MachineEndpointPolicy::new(
            (0..33)
                .map(
                    |i| MachineEndpoint::bearer(Method::POST, format!("/machine/{i}"), TOKEN)
                        .unwrap()
                )
                .collect()
        )
        .is_err()
    );
    assert_eq!(
        format!("{:?}", policy()),
        "MachineEndpointPolicy { routes: 1 }"
    );
}

fn parameterized_app() -> Router {
    let policy = MachineEndpointPolicy::new(vec![
        MachineEndpoint::bearer(Method::PUT, "/api/posts/{id}", TOKEN).unwrap(),
        MachineEndpoint::bearer(Method::DELETE, "/api/posts/{id}", TOKEN).unwrap(),
    ])
    .unwrap();
    let app = Router::new()
        .route(
            "/api/posts/{id}",
            put(|| async { StatusCode::NO_CONTENT }).delete(|| async { StatusCode::NO_CONTENT }),
        )
        .route(
            "/api/posts/{id}/publish",
            put(|| async { StatusCode::NO_CONTENT }),
        );
    apply_security_baseline_with_machine_endpoints(
        app,
        SecurityConfig::default(),
        Environment::Production,
        policy,
    )
    .unwrap()
}

#[tokio::test]
async fn placeholder_route_authenticates_one_segment_only() {
    for (method, path, token, cookie, expected) in [
        (
            "PUT",
            "/api/posts/7",
            Some(TOKEN),
            false,
            StatusCode::NO_CONTENT,
        ),
        (
            "DELETE",
            "/api/posts/a-b_c",
            Some(TOKEN),
            false,
            StatusCode::NO_CONTENT,
        ),
        ("PUT", "/api/posts/7", None, false, StatusCode::UNAUTHORIZED),
        // A dot segment is the route too: the router binds it to `{id}`.
        (
            "PUT",
            "/api/posts/..",
            Some(TOKEN),
            false,
            StatusCode::NO_CONTENT,
        ),
        (
            "PUT",
            "/api/posts/..",
            None,
            false,
            StatusCode::UNAUTHORIZED,
        ),
        (
            "PUT",
            "/api/posts/7",
            Some(TOKEN),
            true,
            StatusCode::UNAUTHORIZED,
        ),
        // Another shape, segment or method is not a machine route: browser CSRF applies.
        (
            "PUT",
            "/api/posts/7/publish",
            Some(TOKEN),
            false,
            StatusCode::FORBIDDEN,
        ),
        (
            "POST",
            "/api/posts/7",
            Some(TOKEN),
            false,
            StatusCode::FORBIDDEN,
        ),
    ] {
        let mut request = Request::builder().method(method).uri(path);
        if let Some(token) = token {
            request = request.header("Authorization", format!("Bearer {token}"));
        }
        if cookie {
            request = request.header("Cookie", "session=anything");
        }
        let response = parameterized_app()
            .oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), expected, "{method} {path}");
    }
}

/// Accepts only a request that carries `X-Fixture-Proof: valid`.
struct HeaderProof;
#[async_trait::async_trait]
impl MachineRequestVerifier for HeaderProof {
    async fn verify(
        &self,
        request: axum::extract::Request,
    ) -> Result<axum::extract::Request, MachineEndpointError> {
        if request
            .headers()
            .get("X-Fixture-Proof")
            .is_some_and(|value| value == "valid")
        {
            Ok(request)
        } else {
            Err(MachineEndpointError::Unauthorized)
        }
    }
}

/// One `PUT` endpoint on `pattern` for each way of registering a credential.
fn endpoints_of_every_kind(pattern: &str) -> Vec<MachineEndpoint> {
    vec![
        MachineEndpoint::bearer(Method::PUT, pattern, TOKEN).unwrap(),
        MachineEndpoint::verified_bearer(Method::PUT, pattern, HeaderProof).unwrap(),
        MachineEndpoint::signed_webhook(Method::PUT, pattern, HeaderProof).unwrap(),
        MachineEndpoint::address_token(Method::PUT, pattern, HeaderProof).unwrap(),
        MachineEndpoint::mutual_tls(Method::PUT, pattern, HeaderProof).unwrap(),
    ]
}

type Runs = std::sync::Arc<std::sync::atomic::AtomicUsize>;

/// A `PUT` route on `pattern` behind `endpoint`, and how often its handler ran.
fn counted_app(
    pattern: &str,
    endpoint: MachineEndpoint,
    environment: Environment,
) -> (Router, Runs) {
    let runs = Runs::default();
    let counter = runs.clone();
    let handler = move || {
        counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        async { StatusCode::OK }
    };
    let app = apply_security_baseline_with_machine_endpoints(
        Router::new().route(pattern, put(handler)),
        SecurityConfig::default(),
        environment,
        MachineEndpointPolicy::new(vec![endpoint]).unwrap(),
    )
    .unwrap();
    (app, runs)
}

/// What a `PUT` request carries besides its path.
#[derive(Debug, Clone, Copy)]
enum Sent {
    Nothing,
    /// A `rullst_csrf` cookie and the same value in `X-CSRF-Token`, which any
    /// client that is not a browser can send.
    CsrfPair(&'static str),
    /// The bearer token and the header that `HeaderProof` accepts.
    Credential,
}

async fn put_status(app: &Router, path: &str, sent: Sent) -> StatusCode {
    let mut request = Request::builder().method("PUT").uri(path);
    match sent {
        Sent::Nothing => {}
        Sent::CsrfPair(value) => {
            request = request
                .header("Cookie", format!("rullst_csrf={value}"))
                .header("X-CSRF-Token", value);
        }
        Sent::Credential => {
            request = request
                .header("Authorization", format!("Bearer {TOKEN}"))
                .header("X-Fixture-Proof", "valid");
        }
    }
    app.clone()
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap()
        .status()
}

#[tokio::test]
async fn a_dot_or_empty_segment_is_authenticated_like_any_other() {
    const PATTERN: &str = "/api/{tenant}/posts/{id}";
    const LONG_TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    let loaded = |runs: &Runs| runs.load(std::sync::atomic::Ordering::SeqCst);
    let mut failures = Vec::new();
    for environment in [Environment::Production, Environment::Development] {
        for endpoint in endpoints_of_every_kind(PATTERN) {
            let kind = endpoint.authentication();
            let (app, runs) = counted_app(PATTERN, endpoint, environment);
            // The router binds each of these to the route's placeholders.
            for path in [
                "/api/acme/posts/7",
                "/api/./posts/7",
                "/api/acme/posts/.",
                "/api/acme/posts/..",
                "/api//posts/7",
                "/api/%2e/posts/7",
                "/api/acme/posts/%2E%2e",
            ] {
                for sent in [
                    Sent::Nothing,
                    Sent::CsrfPair("a"),
                    Sent::CsrfPair(LONG_TOKEN),
                ] {
                    let status = put_status(&app, path, sent).await;
                    if (status, loaded(&runs)) != (StatusCode::UNAUTHORIZED, 0) {
                        failures.push(format!(
                            "{environment:?} {kind:?} {path} {sent:?}: {status}, handler runs {}",
                            loaded(&runs)
                        ));
                        runs.store(0, std::sync::atomic::Ordering::SeqCst);
                    }
                }
            }
            // In staging and production the WAF refuses `../` before any route.
            let status = put_status(&app, "/api/../posts/7", Sent::CsrfPair("a")).await;
            let refused = if environment == Environment::Production {
                StatusCode::FORBIDDEN
            } else {
                StatusCode::UNAUTHORIZED
            };
            if (status, loaded(&runs)) != (refused, 0) {
                failures.push(format!(
                    "{environment:?} {kind:?} /api/../posts/7: {status}, handler runs {}",
                    loaded(&runs)
                ));
                runs.store(0, std::sync::atomic::Ordering::SeqCst);
            }
            // The credential opens them all, once each.
            for (index, path) in [
                "/api/acme/posts/7",
                "/api/./posts/7",
                "/api/acme/posts/.",
                "/api/acme/posts/..",
                "/api//posts/7",
            ]
            .into_iter()
            .enumerate()
            {
                let status = put_status(&app, path, Sent::Credential).await;
                if (status, loaded(&runs)) != (StatusCode::OK, index + 1) {
                    failures.push(format!(
                        "{environment:?} {kind:?} {path} with its credential: {status}, handler runs {}",
                        loaded(&runs)
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Every path of one to four segments drawn from six: empty, the dot
/// segments, an encoded dot and two ordinary names.
fn segment_grid() -> Vec<String> {
    const SEGMENTS: [&str; 6] = ["", ".", "..", "%2e", "api", "posts"];
    let mut paths = Vec::new();
    let mut level = vec![String::new()];
    for _ in 0..4 {
        level = level
            .iter()
            .flat_map(|prefix| {
                SEGMENTS
                    .iter()
                    .map(move |segment| format!("{prefix}/{segment}"))
            })
            .collect();
        paths.extend(level.iter().cloned());
    }
    paths
}

/// axum alone is the oracle: a path it dispatches to the handler must be
/// authenticated, and a path it does not must stay an ordinary request.
#[tokio::test]
async fn the_policy_claims_exactly_the_paths_the_router_dispatches() {
    let paths = segment_grid();
    assert_eq!(paths.len(), 1554);
    let loaded = |runs: &Runs| runs.load(std::sync::atomic::Ordering::SeqCst);
    for (pattern, routed_paths) in [
        ("/api/posts", 1),
        ("/api/{id}", 5),
        ("/api/{id}/", 6),
        ("/api/{a}/{b}", 30),
        ("/api/{tenant}/posts/{id}", 30),
    ] {
        let router = Router::new().route(pattern, put(|| async { StatusCode::OK }));
        let endpoint = MachineEndpoint::bearer(Method::PUT, pattern, TOKEN).unwrap();
        let (app, runs) = counted_app(pattern, endpoint, Environment::Development);
        let mut routed = 0;
        let mut failures = Vec::new();
        for path in &paths {
            let dispatched = match put_status(&router, path, Sent::Nothing).await {
                StatusCode::OK => true,
                StatusCode::NOT_FOUND => false,
                other => panic!("{pattern} {path}: the bare router answered {other}"),
            };
            // Without the credential: refused by the policy, or no route at all.
            let without = put_status(&app, path, Sent::CsrfPair("a")).await;
            let ran_without = loaded(&runs) - routed;
            // With it: the handler, or the browser CSRF check of another path.
            let with = put_status(&app, path, Sent::Credential).await;
            let ran_with = loaded(&runs) - routed - ran_without;
            let expected = if dispatched {
                (StatusCode::UNAUTHORIZED, 0, StatusCode::OK, 1)
            } else {
                (StatusCode::NOT_FOUND, 0, StatusCode::FORBIDDEN, 0)
            };
            if (without, ran_without, with, ran_with) != expected {
                failures.push(format!(
                    "{path} (routed: {dispatched}): {without} and {ran_without} runs without \
                     the credential, {with} and {ran_with} runs with it"
                ));
            }
            routed = loaded(&runs);
        }
        assert!(failures.is_empty(), "{pattern}: {failures:#?}");
        assert_eq!(routed, routed_paths, "{pattern}");
    }
}

#[test]
fn placeholders_must_be_named_whole_segments_after_a_literal_one() {
    for path in [
        "/api/posts/{id}",
        "/api/{tenant}/posts/{id}",
        "/api/posts/{post_id}/comments",
    ] {
        assert!(
            MachineEndpoint::bearer(Method::PUT, path, TOKEN).is_ok(),
            "{path}"
        );
    }
    for path in [
        "/{id}/posts",
        "/api/{}",
        "/api/{*rest}",
        "/api/{a-b}",
        "/api/x{id}",
        "/api/{id",
        "/api/id}",
        "/api/{{id}}",
    ] {
        assert!(
            matches!(
                MachineEndpoint::bearer(Method::PUT, path, TOKEN),
                Err(MachineEndpointError::InvalidRoute)
            ),
            "{path}"
        );
    }
}

#[test]
fn policy_rejects_routes_one_request_could_match_twice() {
    let route = |method, path| MachineEndpoint::bearer(method, path, TOKEN).unwrap();
    for (first, second) in [
        ("/api/posts/{id}", "/api/posts/{post}"),
        ("/api/posts/{id}", "/api/posts/latest"),
        ("/api/{a}/x", "/api/b/{c}"),
    ] {
        assert!(
            matches!(
                MachineEndpointPolicy::new(vec![
                    route(Method::PUT, first),
                    route(Method::PUT, second)
                ]),
                Err(MachineEndpointError::InvalidPolicy)
            ),
            "{first} / {second}"
        );
    }
    for (first, second) in [
        ("/api/posts/{id}", "/api/posts/{id}/publish"),
        ("/api/posts/{id}", "/api/users/{id}"),
    ] {
        assert!(
            MachineEndpointPolicy::new(vec![route(Method::PUT, first), route(Method::PUT, second)])
                .is_ok(),
            "{first} / {second}"
        );
    }
    assert!(
        MachineEndpointPolicy::new(vec![
            route(Method::PUT, "/api/posts/{id}"),
            route(Method::DELETE, "/api/posts/{id}"),
        ])
        .is_ok()
    );
}

// A transport-only extension cannot be forged by an HTTP header.
#[derive(Clone)]
struct FixtureTransportIdentity;

struct TransportVerifier;
#[async_trait::async_trait]
impl MachineRequestVerifier for TransportVerifier {
    async fn verify(
        &self,
        request: axum::extract::Request,
    ) -> Result<axum::extract::Request, MachineEndpointError> {
        if request
            .extensions()
            .get::<FixtureTransportIdentity>()
            .is_none()
        {
            return Err(MachineEndpointError::Unauthorized);
        }
        Ok(request)
    }
}

#[tokio::test]
async fn mutual_tls_requires_transport_identity_and_preserves_the_body() {
    let endpoint =
        MachineEndpoint::mutual_tls(Method::POST, "/machine", TransportVerifier).unwrap();
    assert_eq!(endpoint.authentication(), MachineAuthentication::MutualTls);
    let app = apply_security_baseline_with_machine_endpoints(
        Router::new().route("/machine", post(|body: String| async move { body })),
        SecurityConfig::default(),
        Environment::Production,
        MachineEndpointPolicy::new(vec![endpoint]).unwrap(),
    )
    .unwrap();
    for trusted in [false, true] {
        let mut request = Request::post("/machine")
            .header("X-Client-Cert", "untrusted-proxy-input")
            .body(Body::from("bounded payload"))
            .unwrap();
        if trusted {
            request.extensions_mut().insert(FixtureTransportIdentity);
        }
        let response = app.clone().oneshot(request).await.unwrap();
        assert!(response.headers().contains_key("x-content-type-options"));
        assert_eq!(
            response.status(),
            if trusted {
                StatusCode::OK
            } else {
                StatusCode::UNAUTHORIZED
            }
        );
        if trusted {
            assert_eq!(
                axum::body::to_bytes(response.into_body(), 1024)
                    .await
                    .unwrap(),
                "bounded payload"
            );
        }
    }
}

#[derive(Clone, Copy)]
enum Rewrite {
    None,
    Method,
    Uri,
}

type FixtureMac = hmac::Hmac<sha2::Sha256>;

fn fixture_mac(key: &[u8]) -> FixtureMac {
    <FixtureMac as hmac::KeyInit>::new_from_slice(key).unwrap()
}

struct SignedFixture {
    key: Vec<u8>,
    rewrite: Rewrite,
    calls: std::sync::Arc<std::sync::atomic::AtomicUsize>,
}

#[async_trait::async_trait]
impl MachineRequestVerifier for SignedFixture {
    async fn verify(
        &self,
        request: axum::extract::Request,
    ) -> Result<axum::extract::Request, MachineEndpointError> {
        self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let (mut parts, body) = request.into_parts();
        let bytes = axum::body::to_bytes(body, 1024).await.unwrap();
        let signature = parts
            .headers
            .get("X-Fixture-Signature")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| STANDARD.decode(value).ok())
            .ok_or(MachineEndpointError::Unauthorized)?;
        let mut mac = fixture_mac(&self.key);
        hmac::Mac::update(&mut mac, &bytes);
        hmac::Mac::verify_slice(mac, &signature).map_err(|_| MachineEndpointError::Unauthorized)?;
        match self.rewrite {
            Rewrite::None => {}
            Rewrite::Method => parts.method = Method::DELETE,
            Rewrite::Uri => parts.uri = "/webhook?changed=true".parse().unwrap(),
        }
        Ok(Request::from_parts(parts, Body::from(bytes)))
    }
}

#[tokio::test]
async fn webhook_verification_is_idempotent_and_cannot_rewrite_the_request() {
    let key = b"fixture-webhook-signing-key-0123456789abcdef".to_vec();
    let payload = "event payload";
    let mut mac = fixture_mac(&key);
    hmac::Mac::update(&mut mac, payload.as_bytes());
    let signature = STANDARD.encode(hmac::Mac::finalize(mac).into_bytes());
    for rewrite in [Rewrite::None, Rewrite::Method, Rewrite::Uri] {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let endpoint = MachineEndpoint::signed_webhook(
            Method::POST,
            "/webhook",
            SignedFixture {
                key: key.clone(),
                rewrite,
                calls: calls.clone(),
            },
        )
        .unwrap();
        assert_eq!(
            endpoint.authentication(),
            MachineAuthentication::SignedWebhook
        );
        let policy = MachineEndpointPolicy::new(vec![endpoint]).unwrap();
        let app = apply_security_baseline_with_machine_endpoints(
            Router::new()
                .route("/webhook", post(|body: String| async move { body }))
                .layer(axum::middleware::from_fn(
                    rullst_core::security::csrf_middleware,
                )),
            SecurityConfig::default(),
            Environment::Production,
            policy,
        )
        .unwrap();
        let response = app
            .clone()
            .oneshot(
                Request::post("/webhook")
                    .header("X-Fixture-Signature", &signature)
                    .body(Body::from(payload))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(
            response.status(),
            if matches!(rewrite, Rewrite::None) {
                StatusCode::OK
            } else {
                StatusCode::UNAUTHORIZED
            }
        );
        if matches!(rewrite, Rewrite::None) {
            assert_eq!(
                axum::body::to_bytes(response.into_body(), 1024)
                    .await
                    .unwrap(),
                payload
            );
        }
        let forged = app
            .oneshot(
                Request::post("/webhook")
                    .header("X-Fixture-Signature", &signature)
                    .body(Body::from("altered payload"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(forged.status(), StatusCode::UNAUTHORIZED);
    }
}

#[tokio::test]
async fn development_authenticates_machine_routes_and_requires_csrf_on_the_others() {
    let endpoint = MachineEndpoint::bearer(Method::POST, "/machine", TOKEN).unwrap();
    assert_eq!(endpoint.authentication(), MachineAuthentication::Bearer);
    let app = apply_security_baseline_with_machine_endpoints(
        Router::new()
            .route("/machine", post(|| async { StatusCode::NO_CONTENT }))
            .route("/ordinary", post(|| async { StatusCode::NO_CONTENT })),
        SecurityConfig::default(),
        Environment::Development,
        MachineEndpointPolicy::new(vec![endpoint]).unwrap(),
    )
    .unwrap();
    for (path, headers, expected) in [
        ("/machine", 0, StatusCode::UNAUTHORIZED),
        ("/machine", 1, StatusCode::NO_CONTENT),
        ("/machine", 2, StatusCode::UNAUTHORIZED),
        // Since 13.0.0-alpha.6 development checks the CSRF token too.
        ("/ordinary", 0, StatusCode::FORBIDDEN),
    ] {
        let mut request = Request::post(path);
        for _ in 0..headers {
            request = request.header("Authorization", format!("Bearer {TOKEN}"));
        }
        assert_eq!(
            app.clone()
                .oneshot(request.body(Body::empty()).unwrap())
                .await
                .unwrap()
                .status(),
            expected
        );
    }
}
