//! `waf_body_exempt_fields` and routes with parameters behind the WAF: what
//! an exempt field lets through, what a request cannot make it cover, and
//! that every other rule of the request still applies.

#![allow(clippy::field_reassign_with_default)]

use super::exemption_tests::logged;
use super::*;
use crate::config::{BehaviorVersion, Environment, SecurityConfig};
use axum::{
    Router,
    body::{Bytes, to_bytes},
    http::Request,
    routing::post,
};
use tower::ServiceExt;

fn security() -> SecurityConfig {
    let mut security = SecurityConfig::default();
    security.waf_body_exempt_paths = vec!["/drafts/{id}".to_owned()];
    security.waf_body_exempt_fields = [
        ("/profile", vec!["bio"]),
        ("/posts/{id}/edit", vec!["body", "summary"]),
    ]
    .into_iter()
    .map(|(route, fields)| {
        (
            route.to_owned(),
            fields.into_iter().map(str::to_owned).collect(),
        )
    })
    .collect();
    security
}

fn routes() -> Router {
    let echo = post(|body: Bytes| async move { body });
    Router::new()
        .route("/profile", echo.clone())
        // rullst-access: owner — test fixture that echoes the body
        .route("/posts/{id}/edit", echo.clone())
        // rullst-access: owner — test fixture that echoes the body
        .route("/posts/{id}/delete", echo.clone())
        // rullst-access: owner — test fixture that echoes the body
        .route("/drafts/{id}", echo.clone())
        .route("/items", echo)
}

/// The routes behind `waf_middleware` alone, for an application on `behavior`.
fn waf_app(behavior: BehaviorVersion) -> Router {
    routes()
        .layer(axum::middleware::from_fn(waf_middleware))
        .layer(axum::Extension(security()))
        .layer(axum::Extension(behavior))
}

/// The routes behind the baseline of `environment`.
fn baseline_app(environment: Environment) -> Router {
    crate::security::apply_security_baseline(routes(), security(), environment).unwrap()
}

/// A CSRF token the baseline accepts.
const CSRF: &str = "field-exemption-tests-csrf-token";

const FORM: &str = "application/x-www-form-urlencoded";
const JSON: &str = "application/json";

fn send(path: &str, content_type: &str, body: impl Into<Body>) -> Request<Body> {
    Request::post(path)
        .header(header::CONTENT_TYPE, content_type)
        .header(header::COOKIE, format!("rullst_csrf={CSRF}"))
        .header("x-csrf-token", CSRF)
        .body(body.into())
        .unwrap()
}

/// Percent-encodes `text` as a browser encodes a form value.
fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'*' => {
                char::from(byte).to_string()
            }
            b' ' => "+".to_owned(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

async fn answer(app: &Router, request: Request<Body>) -> (StatusCode, Bytes) {
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let body = to_bytes(response.into_body(), 4 * 1024 * 1024)
        .await
        .unwrap();
    (status, body)
}

async fn status_of(app: &Router, request: Request<Body>) -> StatusCode {
    answer(app, request).await.0
}

/// Text that learners and their tutors write, which the body signatures
/// refuse under every `[app] behavior`.
const FREE_TEXT: &[&str] = &[
    "let css = include_str!(\"../static/page.css\");",
    "cd projeto && ls src/",
    "git log --oneline | cat",
    "cd ../../src && cat main.rs | grep 'select' -- see <script>",
    "JavaScript: The Good Parts",
    "<a href=\"javascript:void(0)\">x</a> and document.cookie",
    "thread::sleep(delay); time.sleep(1)",
    "x' or '1'='1' -- 1; drop table users",
];

/// Text that only the rules added in 13.1.0 refuse.
const FREE_TEXT_13_1: &[&str] = &[
    "I like JS: window.onload = init",
    "<svg viewBox=\"0 0 24 24\"><path d=\"M3 4h18\"/></svg>",
];

#[tokio::test]
async fn an_exempt_field_carries_free_text_and_every_other_field_is_refused() {
    for behavior in [BehaviorVersion::V13_0, BehaviorVersion::V13_1] {
        let app = waf_app(behavior);
        let added = behavior == BehaviorVersion::V13_1;
        for (corpus, refused) in [(FREE_TEXT, true), (FREE_TEXT_13_1, added)] {
            for text in corpus {
                let case = format!("{behavior}: {text}");
                let value = encode(text);

                // The exempt field of each route, as a form and as JSON.
                let form = format!("_token=abc&name=Ana&bio={value}&age=30");
                let (status, body) = answer(&app, send("/profile", FORM, form.clone())).await;
                assert_eq!(
                    (status, &body[..]),
                    (StatusCode::OK, form.as_bytes()),
                    "{case}"
                );
                let json = serde_json::json!({"name": "Ana", "bio": text, "age": 30}).to_string();
                let (status, body) = answer(&app, send("/profile", JSON, json.clone())).await;
                assert_eq!(
                    (status, &body[..]),
                    (StatusCode::OK, json.as_bytes()),
                    "{case}"
                );
                let edit = format!("title=Notes&summary={value}&body={value}");
                assert_eq!(
                    status_of(&app, send("/posts/42/edit", FORM, edit.clone())).await,
                    StatusCode::OK,
                    "{case}"
                );

                // The same text in a field that is not exempt for the route.
                for (path, content_type, body) in [
                    ("/profile", FORM, format!("bio=fine&name={value}")),
                    ("/profile", FORM, format!("bio={value}&name={value}")),
                    ("/profile", FORM, format!("summary={value}")),
                    ("/profile", FORM, format!("bio=fine&{value}")),
                    (
                        "/profile",
                        JSON,
                        serde_json::json!({"bio": "fine", "name": text}).to_string(),
                    ),
                    (
                        "/profile",
                        JSON,
                        serde_json::json!({"bio": text, "tags": [text]}).to_string(),
                    ),
                    (
                        "/profile",
                        JSON,
                        serde_json::json!({ *text: "bio" }).to_string(),
                    ),
                    ("/posts/42/edit", FORM, format!("bio={value}")),
                    ("/posts/42/delete", FORM, edit.clone()),
                    ("/posts/42/edit/", FORM, edit.clone()),
                    ("/posts//edit", FORM, edit.clone()),
                    ("/posts/42/43/edit", FORM, edit.clone()),
                    ("/items", FORM, form.clone()),
                    ("/items", JSON, json.clone()),
                ] {
                    let status = status_of(&app, send(path, content_type, body.clone())).await;
                    assert_eq!(
                        status == StatusCode::FORBIDDEN,
                        refused,
                        "{case}: {path} {body}: {status}"
                    );
                }
            }
        }
    }
}

#[tokio::test]
async fn a_request_cannot_stretch_an_exemption_over_another_field() {
    let app = waf_app(BehaviorVersion::V13_0);
    let script = "%3Cscript%3Ealert(1)%3C%2Fscript%3E";
    for (content_type, body) in [
        // The name sent twice, in any spelling or order.
        (FORM, format!("bio=fine&bio={script}")),
        (FORM, format!("bio={script}&bio=fine")),
        (FORM, format!("bio={script}&b%69o=fine")),
        (FORM, format!("b%69o={script}")),
        (FORM, format!("%62io=fine&bio={script}")),
        (FORM, format!("Bio={script}")),
        (FORM, format!("BIO={script}&bio=fine")),
        (FORM, format!("bio+={script}")),
        (FORM, format!("bio%00={script}")),
        // A body another parser could split elsewhere.
        (FORM, format!("bio=fine;role={script}")),
        (FORM, "bio=fine;role=<script>".to_owned()),
        (FORM, "bio=<script>alert(1)</script>".to_owned()),
        (FORM, r#"{"a":"&bio=","role":"<script>"}"#.to_owned()),
        (FORM, r#"{"bio":"<script>"}"#.to_owned()),
        // A body that is not what its media type says.
        (JSON, format!("bio={script}")),
        (JSON, r#"{"bio":"<script>","bio":"fine"}"#.to_owned()),
        (JSON, r#"{"bio":"fine","bio":"<script>"}"#.to_owned()),
        (JSON, r#"{"b\u0069o":"fine","bio":"<script>"}"#.to_owned()),
        (JSON, r#"{"bio":{"text":"<script>"}}"#.to_owned()),
        (JSON, r#"{"bio":["<script>"]}"#.to_owned()),
        (JSON, r#"{"profile":{"bio":"<script>"}}"#.to_owned()),
        (JSON, r#"[{"bio":"<script>"}]"#.to_owned()),
        (JSON, r#"{"Bio":"<script>"}"#.to_owned()),
        (JSON, r#"{"bio":"x"} {"role":"<script>"}"#.to_owned()),
        (JSON, r#"{"n":1e999,"bio":"\u003cscript\u003e"}"#.to_owned()),
        (JSON, r#"{"bio":"<script>""#.to_owned()),
        // A body without fields.
        ("text/plain", format!("bio={script}")),
        ("text/plain", "bio=<script>".to_owned()),
        ("text/html", "bio=%3Cscript%3E".to_owned()),
        (
            "application/xml",
            "<bio>&lt;script&gt;<script></bio>".to_owned(),
        ),
        ("application/xml", format!("bio={script}")),
    ] {
        assert_eq!(
            status_of(&app, send("/profile", content_type, body.clone())).await,
            StatusCode::FORBIDDEN,
            "{content_type}: {body}"
        );
    }
    // The same field, sent once and as configured, in each media type that
    // has fields.
    for (content_type, body) in [
        (FORM, format!("bio={script}")),
        (
            "application/x-www-form-urlencoded; charset=UTF-8",
            format!("bio={script}"),
        ),
        (
            "Application/X-WWW-Form-Urlencoded",
            format!("bio={script}&role=admin"),
        ),
        (JSON, r#"{"bio":"<script>"}"#.to_owned()),
        (
            "application/vnd.api+json",
            r#"{"bio":"<script>","role":"admin"}"#.to_owned(),
        ),
        (JSON, r#" { "b\u0069o" : "<script>" } "#.to_owned()),
    ] {
        assert_eq!(
            status_of(&app, send("/profile", content_type, body.clone())).await,
            StatusCode::OK,
            "{content_type}: {body}"
        );
    }
}

#[tokio::test]
async fn a_route_without_exempt_fields_has_none() {
    let app = waf_app(BehaviorVersion::V13_0);
    for (content_type, body) in [
        (FORM, "=%3Cscript%3E"),
        (FORM, "xyzzy=%3Cscript%3E"),
        (FORM, "bio=%3Cscript%3E"),
        (FORM, "body=%3Cscript%3E"),
        (JSON, r#"{"":"<script>"}"#),
        (JSON, r#"{"xyzzy":"<script>"}"#),
        (JSON, r#"{"bio":"<script>"}"#),
    ] {
        assert_eq!(
            status_of(&app, send("/items", content_type, body)).await,
            StatusCode::FORBIDDEN,
            "{content_type}: {body}"
        );
    }
    // Nor does a field with an empty or a placeholder name on a route that
    // exempts another one.
    for body in ["=%3Cscript%3E", "xyzzy=%3Cscript%3E", "body=%3Cscript%3E"] {
        assert_eq!(
            status_of(&app, send("/profile", FORM, body)).await,
            StatusCode::FORBIDDEN,
            "{body}"
        );
    }
}

#[tokio::test]
async fn a_route_with_a_parameter_exempts_only_its_own_paths() {
    let app = waf_app(BehaviorVersion::V13_0);
    let sample = "cd ../../src && cat main.rs | grep 'select' -- see <script>";
    for (path, expected) in [
        ("/drafts/7", StatusCode::OK),
        ("/drafts/a-slug_1.2", StatusCode::OK),
        ("/drafts/caf%C3%A9", StatusCode::OK),
        ("/drafts/7/", StatusCode::FORBIDDEN),
        ("/drafts/7/x", StatusCode::FORBIDDEN),
        ("/drafts/", StatusCode::FORBIDDEN),
        ("/drafts", StatusCode::FORBIDDEN),
        ("/Drafts/7", StatusCode::FORBIDDEN),
        ("/drafts/.", StatusCode::FORBIDDEN),
        ("/x/drafts/7", StatusCode::FORBIDDEN),
        ("/items", StatusCode::FORBIDDEN),
    ] {
        assert_eq!(
            status_of(&app, send(path, "text/plain", sample)).await,
            expected,
            "{path}"
        );
    }
    // The rest of the request stays inspected on those paths.
    for request in [
        send("/drafts/7?q=%3Cscript%3E", "text/plain", "fine"),
        send("/drafts/..%2f..%2fetc%2fpasswd", "text/plain", "fine"),
        Request::post("/drafts/7")
            .header(header::COOKIE, "q=../../etc/passwd")
            .body(Body::from("fine"))
            .unwrap(),
    ] {
        assert_eq!(status_of(&app, request).await, StatusCode::FORBIDDEN);
    }
}

#[tokio::test]
async fn an_exempt_field_leaves_every_other_check_of_the_request_in_place() {
    let app = waf_app(BehaviorVersion::V13_0);
    let exempt = "bio=%3Cscript%3E";
    assert_eq!(
        status_of(&app, send("/profile", FORM, exempt)).await,
        StatusCode::OK
    );
    for (case, request, expected) in [
        (
            "query",
            send("/profile?q=%3Cscript%3E", FORM, exempt),
            StatusCode::FORBIDDEN,
        ),
        (
            "query field of the same name",
            send("/profile?bio=%3Cscript%3E", FORM, "bio=fine"),
            StatusCode::FORBIDDEN,
        ),
        (
            "cookie",
            Request::post("/profile")
                .header(header::CONTENT_TYPE, FORM)
                .header(header::COOKIE, "bio=<script>")
                .body(Body::from(exempt))
                .unwrap(),
            StatusCode::FORBIDDEN,
        ),
        (
            "referer",
            Request::post("/profile")
                .header(header::CONTENT_TYPE, FORM)
                .header(header::REFERER, "https://x.example/?bio=<script>")
                .body(Body::from(exempt))
                .unwrap(),
            StatusCode::FORBIDDEN,
        ),
        (
            "user agent",
            Request::post("/profile")
                .header(header::CONTENT_TYPE, FORM)
                .header(header::USER_AGENT, "GPTBot/1.0")
                .body(Body::from(exempt))
                .unwrap(),
            StatusCode::FORBIDDEN,
        ),
        (
            "encoding",
            Request::post("/profile")
                .header(header::CONTENT_TYPE, FORM)
                .header(header::CONTENT_ENCODING, "gzip")
                .body(Body::from(exempt))
                .unwrap(),
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
        ),
        (
            "declared length",
            Request::post("/profile")
                .header(header::CONTENT_TYPE, FORM)
                .header(header::CONTENT_LENGTH, "1048577")
                .body(Body::from(exempt))
                .unwrap(),
            StatusCode::PAYLOAD_TOO_LARGE,
        ),
        (
            "length",
            send("/profile", FORM, format!("bio={}", "a".repeat(1_048_576))),
            StatusCode::PAYLOAD_TOO_LARGE,
        ),
        (
            "UTF-8",
            send("/profile", FORM, vec![b'b', b'i', b'o', b'=', 0xff]),
            StatusCode::BAD_REQUEST,
        ),
    ] {
        assert_eq!(status_of(&app, request).await, expected, "{case}");
    }
}

#[tokio::test]
async fn a_large_body_keeps_its_exempt_field_on_the_blocking_pool() {
    let app = waf_app(BehaviorVersion::V13_0);
    // Over 64 KiB, so the body is screened off the worker thread.
    let filler = "a".repeat(70_000);
    let exempt = format!("bio=%3Cscript%3E{filler}&name=Ana");
    assert_eq!(
        status_of(&app, send("/profile", FORM, exempt)).await,
        StatusCode::OK
    );
    let other = format!("bio=fine{filler}&name=%3Cscript%3E");
    assert_eq!(
        status_of(&app, send("/profile", FORM, other)).await,
        StatusCode::FORBIDDEN
    );
    let json = serde_json::json!({"bio": format!("<script>{filler}"), "n": 1}).to_string();
    assert_eq!(
        status_of(&app, send("/profile", JSON, json)).await,
        StatusCode::OK
    );
    let json = serde_json::json!({"bio": filler, "name": "<script>"}).to_string();
    assert_eq!(
        status_of(&app, send("/profile", JSON, json)).await,
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn the_production_baseline_honours_exempt_fields_and_keeps_csrf() {
    let app = baseline_app(Environment::Production);
    let exempt = "bio=cd+..%2Fsrc+%26%26+ls&name=Ana";
    let (status, body) = answer(&app, send("/profile", FORM, exempt)).await;
    assert_eq!((status, &body[..]), (StatusCode::OK, exempt.as_bytes()));
    let (status, body) = answer(&app, send("/posts/7/edit", FORM, "body=%3Cscript%3E")).await;
    assert_eq!(
        (status, &body[..]),
        (StatusCode::OK, &b"body=%3Cscript%3E"[..])
    );

    let refused = "bio=fine&name=cd+..%2Fsrc+%26%26+ls";
    let (status, body) = answer(&app, send("/profile", FORM, refused)).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(
        &body[..],
        b"Access Denied: Malicious pattern detected by Rullst Shield WAF."
    );
    // The WAF passes the exempt field; CSRF still refuses a request without
    // its token.
    let cookieless = Request::post("/profile")
        .header(header::CONTENT_TYPE, FORM)
        .body(Body::from(exempt))
        .unwrap();
    let (status, body) = answer(&app, cookieless).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(&body[..], b"CSRF token cookie missing");
}

#[tokio::test]
async fn development_reports_what_an_exempt_field_does_not_cover() {
    let app = baseline_app(Environment::Development);
    for (path, content_type, body) in [
        ("/profile", FORM, "bio=cd+..%2Fsrc+%26%26+ls&name=Ana"),
        ("/profile", JSON, r#"{"bio":"<script>","name":"Ana"}"#),
        ("/posts/7/edit", FORM, "body=%3Cscript%3E&summary=x%27--"),
        ("/drafts/7", "text/plain", "cd ../src && ls"),
    ] {
        let (status, echoed, logs) = logged(app.clone(), send(path, content_type, body)).await;
        assert_eq!((status, &echoed[..]), (StatusCode::OK, body.as_bytes()));
        assert_eq!(logs, "", "{path} {body}");
    }
    for (path, content_type, body) in [
        ("/profile", FORM, "bio=fine&name=cd+..%2Fsrc+%26%26+ls"),
        ("/profile", FORM, "bio=%3Cscript%3E&bio=fine"),
        ("/profile", JSON, r#"{"bio":"fine","name":"<script>"}"#),
        ("/profile", "text/plain", "bio=%3Cscript%3E"),
        ("/posts/7/delete", FORM, "body=%3Cscript%3E"),
        ("/items", "text/plain", "cd ../src && ls"),
    ] {
        let (status, echoed, logs) = logged(app.clone(), send(path, content_type, body)).await;
        // Development passes the request on and logs the rule and the path.
        assert_eq!((status, &echoed[..]), (StatusCode::OK, body.as_bytes()));
        assert_eq!(logs.lines().count(), 1, "{path} {body}: {logs}");
        assert!(logs.contains("rule=\"body-signature\""), "{logs}");
        assert!(logs.contains(&format!("path=\"{path}\"")), "{logs}");
        assert!(!logs.contains("script") && !logs.contains("bio"), "{logs}");
    }
}
