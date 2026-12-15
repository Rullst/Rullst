#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::field_reassign_with_default
)]

use super::*;
use crate::security::{CspNonce, CsrfToken};
use axum::{
    body::{Body, to_bytes},
    extract::Extension,
    http::{Request, StatusCode, header},
    routing::{get, post},
};
use tower::ServiceExt;

fn production_app() -> Router {
    let mut security = SecurityConfig::default();
    security.csrf_same_site = "Strict".to_string();
    security.cors_allow_origins = vec!["https://academy.example".to_string()];
    security.cors_allow_credentials = true;
    let app = Router::new()
        .route(
            "/",
            get(
                |Extension(nonce): Extension<CspNonce>,
                 Extension(csrf): Extension<CsrfToken>,
                 Extension(config): Extension<SecurityConfig>| async move {
                    // A page: only a document's policy carries the nonce.
                    axum::response::Html(format!(
                        "{}|{}|{}",
                        nonce.as_str(),
                        csrf.as_str(),
                        config.csrf_same_site
                    ))
                },
            ),
        )
        .route("/write", post(|| async { StatusCode::NO_CONTENT }));
    apply_security_baseline(app, security, Environment::Production)
        .expect("production security baseline")
}

fn browser_request(method: http::Method, path: &str) -> http::request::Builder {
    Request::builder()
        .method(method)
        .uri(path)
        .header(header::USER_AGENT, "Mozilla/5.0")
        .header(header::ORIGIN, "https://academy.example")
}

#[tokio::test]
async fn production_baseline_composes_nonce_cors_csrf_and_headers() {
    // TM-NEXUS-05: a cookie-authenticated write is denied before the handler
    // unless the exact double-submit token accompanies the request.
    let app = production_app();
    let response = app
        .clone()
        .oneshot(
            browser_request(http::Method::GET, "/")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers().get(header::ACCESS_CONTROL_ALLOW_ORIGIN),
        Some(&http::HeaderValue::from_static("https://academy.example")),
    );
    assert_eq!(
        response
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_CREDENTIALS),
        Some(&http::HeaderValue::from_static("true")),
    );
    assert_eq!(
        response.headers().get(header::X_FRAME_OPTIONS),
        Some(&http::HeaderValue::from_static("DENY")),
    );
    let csp = response
        .headers()
        .get(header::CONTENT_SECURITY_POLICY)
        .expect("CSP header")
        .to_str()
        .expect("CSP text")
        .to_string();
    let cookie = response
        .headers()
        .get(header::SET_COOKIE)
        .expect("CSRF cookie")
        .to_str()
        .expect("CSRF cookie text")
        .to_string();
    let body = to_bytes(response.into_body(), 1024).await.unwrap();
    let body = std::str::from_utf8(&body).expect("baseline response text");
    let mut fields = body.split('|');
    let nonce = fields.next().expect("nonce field");
    let csrf = fields.next().expect("CSRF field");
    assert_eq!(fields.next(), Some("Strict"));
    assert!(csp.contains(&format!("'nonce-{nonce}'")));
    // The page gets the cookie token masked for this response.
    let cookie_token = cookie
        .strip_prefix("rullst_csrf=")
        .and_then(|rest| rest.split(';').next())
        .expect("CSRF cookie token");
    assert_eq!((cookie_token.len(), csrf.len()), (32, 86));
    assert!(cookie.contains("SameSite=Strict"));
    assert!(cookie.contains("; Secure"));

    let denied = app
        .clone()
        .oneshot(
            browser_request(http::Method::POST, "/write")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(denied.status(), StatusCode::FORBIDDEN);
    assert!(
        denied
            .headers()
            .contains_key(header::CONTENT_SECURITY_POLICY)
    );

    let accepted = app
        .oneshot(
            browser_request(http::Method::POST, "/write")
                .header(header::COOKIE, format!("rullst_csrf={cookie_token}"))
                .header("x-csrf-token", csrf)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(accepted.status(), StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn production_baseline_without_cors_runs_every_layer() {
    let app = Router::new()
        .route(
            "/",
            get(
                |Extension(nonce): Extension<CspNonce>,
                 Extension(csrf): Extension<CsrfToken>,
                 Extension(config): Extension<SecurityConfig>,
                 Extension(environment): Extension<Environment>| async move {
                    axum::response::Html(format!(
                        "{}|{}|{}|{environment:?}",
                        nonce.as_str(),
                        csrf.as_str(),
                        config.csrf_same_site
                    ))
                },
            ),
        )
        .route("/write", post(|| async { StatusCode::NO_CONTENT }));
    let app = apply_security_baseline(app, SecurityConfig::default(), Environment::Staging)
        .expect("staging security baseline");
    let get_page = |agent: &str| {
        Request::get("/")
            .header(header::USER_AGENT, agent)
            .body(Body::empty())
            .unwrap()
    };

    let response = app.clone().oneshot(get_page("Mozilla/5.0")).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::X_FRAME_OPTIONS], "DENY");
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    assert!(
        !response
            .headers()
            .contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN)
    );
    let csp = response.headers()[header::CONTENT_SECURITY_POLICY]
        .to_str()
        .unwrap()
        .to_string();
    let cookie = response.headers()[header::SET_COOKIE]
        .to_str()
        .unwrap()
        .to_string();
    let body = to_bytes(response.into_body(), 1024).await.unwrap();
    let body = std::str::from_utf8(&body).unwrap().to_string();
    let fields: Vec<&str> = body.split('|').collect();
    assert_eq!(fields[2..], ["Lax", "Staging"]);
    assert!(csp.contains(&format!("'nonce-{}'", fields[0])), "{csp}");
    // The page's token may be a masked form of the cookie's.
    assert!(!fields[1].is_empty());
    assert!(cookie.starts_with("rullst_csrf="), "{cookie}");
    assert!(
        cookie.ends_with("; Path=/; SameSite=Lax; Secure"),
        "{cookie}"
    );

    // The WAF and CSRF refusals still carry the secure headers.
    for request in [
        get_page("GPTBot/1.0"),
        Request::post("/write").body(Body::empty()).unwrap(),
    ] {
        let refused = app.clone().oneshot(request).await.unwrap();
        assert_eq!(refused.status(), StatusCode::FORBIDDEN);
        assert!(
            refused
                .headers()
                .contains_key(header::CONTENT_SECURITY_POLICY)
        );
        assert_eq!(refused.headers()[header::X_FRAME_OPTIONS], "DENY");
    }
}

#[tokio::test]
async fn cors_preflight_is_exact_and_unlisted_origins_receive_no_grant() {
    let app = production_app();
    let preflight = app
        .clone()
        .oneshot(
            browser_request(http::Method::OPTIONS, "/write")
                .header(header::ACCESS_CONTROL_REQUEST_METHOD, "POST")
                .header(header::ACCESS_CONTROL_REQUEST_HEADERS, "x-csrf-token")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(preflight.status(), StatusCode::OK);
    assert_eq!(
        preflight.headers().get(header::ACCESS_CONTROL_ALLOW_ORIGIN),
        Some(&http::HeaderValue::from_static("https://academy.example")),
    );

    let unlisted = app
        .oneshot(
            Request::builder()
                .uri("/")
                .header(header::USER_AGENT, "Mozilla/5.0")
                .header(header::ORIGIN, "https://evil.example")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unlisted.status(), StatusCode::OK);
    assert!(
        !unlisted
            .headers()
            .contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN)
    );
}

#[tokio::test]
async fn shared_baseline_shares_arc_security_config_without_owned_clone() {
    let mut security = SecurityConfig::default();
    security.csrf_same_site = "Strict".to_string();
    security.user_agent_blocklist = vec!["custom-bot".to_string()];
    let shared = Arc::new(security.clone());

    let inspect = |owned: Option<Extension<SecurityConfig>>,
                   arc: Option<Extension<Arc<SecurityConfig>>>| async move {
        format!(
            "owned={}|shared={}",
            owned.is_some(),
            arc.as_ref()
                .map(|Extension(cfg)| cfg.csrf_same_site.as_str())
                .unwrap_or("none")
        )
    };

    let shared_app = apply_security_baseline_shared(
        Router::new().route("/", get(inspect)),
        Arc::clone(&shared),
        Environment::Production,
    )
    .expect("shared security baseline");

    let ok = shared_app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/")
                .header(header::USER_AGENT, "Mozilla/5.0")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ok.status(), StatusCode::OK);
    let set_cookie = ok.headers()[header::SET_COOKIE].to_str().unwrap();
    assert!(set_cookie.contains("SameSite=Strict"), "{set_cookie}");
    let body = to_bytes(ok.into_body(), 1024).await.unwrap();
    assert_eq!(&body[..], b"owned=false|shared=Strict");

    // WAF reads the shared Arc<SecurityConfig> too.
    let blocked = shared_app
        .oneshot(
            Request::builder()
                .uri("/")
                .header(header::USER_AGENT, "custom-bot/1.0")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(blocked.status(), StatusCode::FORBIDDEN);

    // 13.0 apply_security_baseline keeps owned Extension<SecurityConfig> and also exposes Arc.
    let compat_app = apply_security_baseline(
        Router::new().route("/", get(inspect)),
        security,
        Environment::Production,
    )
    .expect("13.0 compatible baseline");
    let compat = compat_app
        .oneshot(
            Request::builder()
                .uri("/")
                .header(header::USER_AGENT, "Mozilla/5.0")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(compat.status(), StatusCode::OK);
    let body = to_bytes(compat.into_body(), 1024).await.unwrap();
    assert_eq!(&body[..], b"owned=true|shared=Strict");
}

/// A `text/plain` write with a valid CSRF pair and a body the WAF refuses.
fn script_post(path: &str) -> Request<Body> {
    Request::post(path)
        .header(header::CONTENT_TYPE, "text/plain")
        .header(header::COOKIE, "rullst_csrf=nested-baseline-token")
        .header("x-csrf-token", "nested-baseline-token")
        .body(Body::from("<script>alert(1)</script>"))
        .unwrap()
}

#[tokio::test]
async fn a_shared_baseline_reads_its_own_configuration_inside_an_owned_one() {
    let mut outer = SecurityConfig::default();
    outer.waf_body_exempt_paths = vec!["/notes".to_string()];
    let notes = || Router::new().route("/notes", axum::routing::post(|| async { "saved" }));
    let nested = |inner: Router| {
        apply_security_baseline(inner, outer.clone(), Environment::Production)
            .expect("outer baseline")
    };

    // The outer configuration alone exempts the body.
    let outer_only = nested(notes());
    let response = outer_only.oneshot(script_post("/notes")).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);

    // An inner baseline without the exemption inspects it, whichever way it
    // carries its configuration: the innermost baseline's is the one read.
    let owned_inner =
        apply_security_baseline(notes(), SecurityConfig::default(), Environment::Production)
            .expect("inner owned baseline");
    let shared_inner = apply_security_baseline_shared(
        notes(),
        Arc::new(SecurityConfig::default()),
        Environment::Production,
    )
    .expect("inner shared baseline");
    for (name, inner) in [("owned", owned_inner), ("shared", shared_inner)] {
        let response = nested(inner).oneshot(script_post("/notes")).await.unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN, "{name}");
    }
}

#[tokio::test]
async fn a_shared_baseline_leaves_no_owned_configuration_to_extract() {
    let handler =
        |Extension(config): Extension<SecurityConfig>| async move { config.csrf_same_site };
    let shared = apply_security_baseline_shared(
        Router::new().route("/", get(handler)),
        Arc::new(SecurityConfig::default()),
        Environment::Production,
    )
    .expect("shared security baseline")
    // An owned value from outside the baseline does not reach the handler.
    .layer(Extension(SecurityConfig::default()));
    let response = shared
        .oneshot(Request::get("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    // axum's answer to a missing request extension.
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let owned = apply_security_baseline(
        Router::new().route("/", get(handler)),
        SecurityConfig::default(),
        Environment::Production,
    )
    .expect("owned security baseline");
    let response = owned
        .oneshot(Request::get("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
}
