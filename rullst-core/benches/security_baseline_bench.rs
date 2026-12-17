//! What the CSRF token, the CSP nonce and the Core security baseline cost
//! per request, under the 13.0 rules and under `[app] behavior = "13.1"`
//! (issue #1002, PR #958).
//!
//! - `csrf/*` and `csp_nonce/*`: the public primitives, and `csrf_middleware`
//!   alone minting a token (no cookie), masking it (cookie sent) and
//!   verifying a masked `X-CSRF-Token` on a `POST`.
//! - `security_stack/<request>/<mode>`: the full baseline in production.
//!   `13.0` is `apply_security_baseline`, which clones an owned
//!   `SecurityConfig` into every request, with the 13.0 WAF rules; `13.1` is
//!   `apply_security_baseline_shared`, which shares one
//!   `Arc<SecurityConfig>`, with the 13.1 WAF rules, as `Server` builds them
//!   for each `[app] behavior`. `no_layers` is the same request on the same
//!   routes without any layer.
//! - `reference/*` does not call Rullst; the gate divides the primitives'
//!   figures by it.
//!
//! `.github/check-hot-path-benches.py` gates these figures with ratios
//! measured in the same job (`.github/hot-path-benches/budget.toml`).

use axum::Router;
use axum::body::Body;
use axum::extract::Request;
use axum::http::{Extensions, StatusCode, header};
use axum::response::Html;
use axum::routing::get;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use rand::Rng;
use rullst_core::config::{BehaviorVersion, Environment, SecurityConfig};
use rullst_core::security::{
    CspNonce, apply_security_baseline, apply_security_baseline_shared, csrf_middleware,
    generate_csrf_token, mask_csrf_token,
};
use std::hint::black_box;
use std::sync::Arc;
use tower::ServiceExt;

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("Tokio runtime")
}

/// `GET` and `POST` `/text`, and `GET` `/html` (a document, so the header
/// layer sends a CSP nonce).
fn routes() -> Router {
    Router::new()
        .route(
            "/text",
            get(|| async { "hello" }).post(|| async { StatusCode::NO_CONTENT }),
        )
        .route(
            "/html",
            get(|| async { Html("<!doctype html><title>t</title><p>hello</p>") }),
        )
}

/// The cookie token every request of these benchmarks sends, and a masked
/// copy of it for the `X-CSRF-Token` header.
struct Token {
    cookie: String,
    masked: String,
}

impl Token {
    fn new() -> Self {
        let cookie = generate_csrf_token();
        let masked = mask_csrf_token(&cookie).expect("valid cookie token");
        Self {
            cookie: format!("rullst_csrf={cookie}"),
            masked,
        }
    }
}

/// The measured requests: their name and how to build one.
#[derive(Clone, Copy)]
enum Probe {
    /// `GET /text` without a cookie: the CSRF layer mints the token.
    TextMint,
    /// `GET /text` with the cookie: the CSRF layer masks it.
    TextCookie,
    /// `GET /html` with the cookie: masked token and CSP nonce.
    HtmlCookie,
    /// `POST /text` with the cookie and the masked header: verification.
    PostVerify,
}

impl Probe {
    const ALL: [Self; 4] = [
        Self::TextMint,
        Self::TextCookie,
        Self::HtmlCookie,
        Self::PostVerify,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::TextMint => "text_mint",
            Self::TextCookie => "text_cookie",
            Self::HtmlCookie => "html_cookie",
            Self::PostVerify => "post_verify",
        }
    }

    fn expected(self) -> StatusCode {
        match self {
            Self::PostVerify => StatusCode::NO_CONTENT,
            _ => StatusCode::OK,
        }
    }

    fn request(self, token: &Token) -> Request {
        let builder = match self {
            Self::TextMint => return get_request("/text"),
            Self::TextCookie => Request::get("/text"),
            Self::HtmlCookie => Request::get("/html"),
            Self::PostVerify => Request::post("/text")
                .header("x-csrf-token", token.masked.as_str())
                .header(header::CONTENT_LENGTH, 0),
        };
        builder
            .header(header::COOKIE, token.cookie.as_str())
            .body(Body::empty())
            .expect("valid request")
    }
}

fn get_request(uri: &str) -> Request {
    Request::get(uri)
        .body(Body::empty())
        .expect("valid request")
}

/// Sends `probe` once and checks its status, so a refused request (a much
/// shorter path) is never measured.
fn assert_status(
    rt: &tokio::runtime::Runtime,
    app: &Router,
    probe: Probe,
    token: &Token,
    mode: &str,
) {
    let status = rt
        .block_on(app.clone().oneshot(probe.request(token)))
        .expect("infallible router")
        .status();
    assert_eq!(status, probe.expected(), "{} under {mode}", probe.name());
}

fn bench_primitives(c: &mut Criterion) {
    let cookie = generate_csrf_token();
    let masked = mask_csrf_token(&cookie).expect("valid cookie token");
    let mut group = c.benchmark_group("csrf");
    group.bench_function("generate_csrf_token", |b| b.iter(generate_csrf_token));
    group.bench_function("mask_csrf_token", |b| {
        b.iter(|| mask_csrf_token(black_box(&cookie)));
    });
    group.finish();
    assert_ne!(masked, cookie);

    let mut group = c.benchmark_group("csp_nonce");
    group.bench_function("generate", |b| b.iter(CspNonce::generate));
    // What the header layer does for a document: a deferred nonce stored in
    // the request's extensions, drawn when the page reads it.
    group.bench_function("get_or_insert_and_read", |b| {
        b.iter(|| {
            let mut extensions = Extensions::new();
            let nonce = CspNonce::get_or_insert(&mut extensions);
            black_box(nonce.as_str().len())
        });
    });
    group.finish();

    // The least a masked token costs: 64 random bytes from the thread's
    // CSPRNG, encoded as the 86 characters of a masked 32-byte token.
    let mut group = c.benchmark_group("reference");
    group.bench_function("rng_base64_64b", |b| {
        b.iter(|| {
            let mut bytes = [0_u8; 64];
            rand::rng().fill_bytes(&mut bytes);
            URL_SAFE_NO_PAD.encode(bytes)
        });
    });
    group.finish();
}

/// `csrf_middleware` alone, with the application's configuration in an
/// extension as the baseline installs it.
fn bench_csrf_middleware(c: &mut Criterion) {
    let rt = runtime();
    let token = Token::new();
    let app = routes()
        .layer(axum::middleware::from_fn(csrf_middleware))
        .layer(axum::Extension(Environment::Production))
        .layer(axum::Extension(Arc::new(SecurityConfig::default())));
    let mut group = c.benchmark_group("csrf_middleware");
    for probe in [Probe::TextMint, Probe::TextCookie, Probe::PostVerify] {
        assert_status(&rt, &app, probe, &token, "csrf_middleware");
        group.bench_function(probe.name(), |b| {
            b.to_async(&rt)
                .iter(|| app.clone().oneshot(black_box(probe.request(&token))));
        });
    }
    group.finish();
}

/// The production baseline as `Server` builds it for `behavior`.
fn baseline(behavior: BehaviorVersion) -> Router {
    let app = match behavior {
        BehaviorVersion::V13_0 => {
            apply_security_baseline(routes(), SecurityConfig::default(), Environment::Production)
        }
        _ => apply_security_baseline_shared(
            routes(),
            Arc::new(SecurityConfig::default()),
            Environment::Production,
        ),
    };
    app.expect("default configuration")
        .layer(axum::Extension(behavior))
}

fn bench_security_stack(c: &mut Criterion) {
    let rt = runtime();
    let token = Token::new();
    let stacks = [
        ("no_layers", routes()),
        ("13.0", baseline(BehaviorVersion::V13_0)),
        ("13.1", baseline(BehaviorVersion::V13_1)),
    ];
    let mut group = c.benchmark_group("security_stack");
    for probe in Probe::ALL {
        for (mode, app) in &stacks {
            assert_status(&rt, app, probe, &token, mode);
            group.bench_function(BenchmarkId::new(probe.name(), mode), |b| {
                b.to_async(&rt)
                    .iter(|| app.clone().oneshot(black_box(probe.request(&token))));
            });
        }
    }
    group.finish();
}

criterion_group!(
    name = benches;
    config = Criterion::default().sample_size(100);
    targets = bench_primitives, bench_csrf_middleware, bench_security_stack
);
criterion_main!(benches);
