//! Text that 13.0.0 refused for its wording and that passes since 13.1.0
//! under every `[app] behavior`, in each place the WAF reads; the same words
//! where they are an attack; and the snippets that stay refused outside a
//! field of `waf_body_exempt_fields`.

use super::*;
use crate::config::BehaviorVersion;
use axum::{Router, body::Bytes, http::Request, routing::post};
use tower::ServiceExt;

const BEHAVIORS: [BehaviorVersion; 2] = [BehaviorVersion::V13_0, BehaviorVersion::V13_1];

/// Sentences that name the language before a colon, and Rust source that
/// sleeps for a `Duration`.
const ACCEPTED_SINCE_13_1: &[&str] = &[
    "In JavaScript: use let",
    "In JavaScript: use let instead of var",
    "I teach JavaScript: closures, promises and modules",
    "Aprenda JavaScript: vari\u{e1}veis e fun\u{e7}\u{f5}es",
    "Linguagens da semana\nRust e JavaScript:\n- vetores",
    "std::thread::sleep(Duration::from_millis(10));",
    "tokio::time::sleep(Duration::from_secs(1)).await;",
    "thread::sleep(std::time::Duration::from_secs(2));",
    "sleep(tokio::time::Duration::from_millis(250)).await",
    "fn main() { std::thread::sleep(Duration::from_secs_f64(0.5)); }",
];

/// The same words where a browser reads a URL scheme or a database runs a
/// delay: refused by 13.0.0 and since.
const STILL_REFUSED: &[&str] = &[
    "javascript:alert(1)",
    "JavaScript: alert(1)",
    " javascript: alert(1)",
    "\tjavascript: alert(1)",
    "see\njavascript: alert(1)",
    "click javascript:alert(1)",
    "In JavaScript:alert(1)",
    "<a href=\"javascript: alert(1)\">x</a>",
    "<a href=' javascript: x'>",
    "<a href=javascript: x>",
    "background: url( javascript: x)",
    "[x](javascript: alert(1))",
    "[x]: javascript: alert(1)",
    "Location: javascript: alert(1)",
    "0; javascript: alert(1)",
    "0 javascript: alert(1)",
    "x=javascript: y",
    "In JavaScript: use javascript:alert(1)",
    "1 AND SLEEP(5)",
    "1' and sleep(5)-- ",
    "sleep(5)",
    "sleep(if(1=1,5,0))",
    "sleep(delay)",
    "sleep(Duration)",
    "sleep(duration::numeric(5,2))",
    "sleep( Duration::from_secs(1))",
    "sleep(Duration::from_secs (1))",
    "sleep(Duration :: from_secs(1))",
    "sleep(x::Duration::from_secs(1))",
    "sleep(5) -- Duration::from_secs(1)",
    "sleep(Duration::from_secs(1)); select sleep(5)",
    "time.sleep(1)",
    "Thread.sleep(1000);",
    "DBMS_LOCK.SLEEP(5)",
    "pg_sleep(5)",
    "pg_sleep(Duration::from_secs(1))",
    "benchmark(1000000,md5(1))",
    "'; waitfor delay '0:0:5'--",
];

/// Snippets of the same reports whose rules are unchanged: each is, byte for
/// byte, what an injected shell fragment or an include directive looks like.
/// A route that takes such text names its field in `waf_body_exempt_fields`
/// (`field_exemption_tests`).
const REFUSED_OUTSIDE_AN_EXEMPT_FIELD: &[&str] = &[
    "let css = include_str!(\"../static/page.css\");",
    "cd projeto && ls src/",
    "git log --oneline | cat",
];

/// Percent-encodes every byte outside the URL unreserved set.
fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                char::from(byte).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

/// Encodes `text` as a browser encodes a form value: `+` for a space.
fn form_encode(text: &str) -> String {
    encode(text).replace("%20", "+")
}

/// Echoes a body behind `waf_middleware` for an application on `behavior`.
fn echo_app(behavior: BehaviorVersion) -> Router {
    Router::new()
        .route("/items", post(|body: Bytes| async move { body }))
        .layer(axum::middleware::from_fn(waf_middleware))
        .layer(axum::Extension(behavior))
}

/// Every place of a request in which the WAF reads `text`, by name.
fn requests(text: &str) -> Vec<(&'static str, Request<Body>)> {
    let post = || Request::post("/items");
    let body = |content_type: &str, body: String| {
        post()
            .header(header::CONTENT_TYPE, content_type)
            .body(Body::from(body))
            .unwrap()
    };
    let (form, json) = ("application/x-www-form-urlencoded", "application/json");
    vec![
        (
            "query",
            Request::post(format!("/items?q={}", encode(text)))
                .body(Body::empty())
                .unwrap(),
        ),
        (
            "referer",
            post()
                .header(
                    header::REFERER,
                    format!("https://a.example/?q={}", encode(text)),
                )
                .body(Body::empty())
                .unwrap(),
        ),
        (
            "cookie",
            post()
                .header(header::COOKIE, format!("theme=dark; q={}", encode(text)))
                .body(Body::empty())
                .unwrap(),
        ),
        ("form", body(form, format!("name=Ana&bio={}", encode(text)))),
        (
            "browser form",
            body(form, format!("bio={}&name=Ana", form_encode(text))),
        ),
        ("text", body("text/plain", format!("Notes: {text}"))),
        (
            "json",
            body(json, serde_json::json!({ "n": 1, "bio": text }).to_string()),
        ),
        (
            "nested json",
            body(
                json,
                serde_json::json!({ "a": [{ "bio": text }] }).to_string(),
            ),
        ),
        (
            "json key",
            body(json, serde_json::json!({ text: 1 }).to_string()),
        ),
        (
            "xml",
            body(
                "application/xml",
                format!("<note>{}</note>", text.replace('<', "&lt;")),
            ),
        ),
    ]
}

#[tokio::test]
async fn a_sentence_and_rust_source_pass_wherever_the_waf_reads() {
    for behavior in BEHAVIORS {
        let app = echo_app(behavior);
        for text in ACCEPTED_SINCE_13_1 {
            for (place, request) in requests(text) {
                let status = app.clone().oneshot(request).await.unwrap().status();
                assert_eq!(status, StatusCode::OK, "{behavior} {place}: {text}");
            }
            for rules in [Ruleset::V13_0, Ruleset::V13_1] {
                let inspection = MultipartFieldInspection::Enforce(rules);
                assert!(!inspection.refuses("/items", "bio", text), "{text}");
                assert!(!inspection.refuses("/items", text, "bio"), "{text}");
            }
        }
    }
}

#[tokio::test]
async fn the_same_words_as_an_attack_are_refused_wherever_the_waf_reads() {
    for behavior in BEHAVIORS {
        let app = echo_app(behavior);
        for text in STILL_REFUSED.iter().chain(REFUSED_OUTSIDE_AN_EXEMPT_FIELD) {
            for (place, request) in requests(text) {
                // A value that starts the text reads as one: only the places
                // that put the text after a delimiter are compared.
                if place == "text" || place == "xml" {
                    continue;
                }
                let status = app.clone().oneshot(request).await.unwrap().status();
                assert_eq!(status, StatusCode::FORBIDDEN, "{behavior} {place}: {text}");
            }
            for content_type in ["text/plain", "application/xml", "text/markdown"] {
                let request = Request::post("/items")
                    .header(header::CONTENT_TYPE, content_type)
                    .body(Body::from(text.to_string()))
                    .unwrap();
                let status = app.clone().oneshot(request).await.unwrap().status();
                assert_eq!(
                    status,
                    StatusCode::FORBIDDEN,
                    "{behavior} {content_type}: {text}"
                );
            }
            for rules in [Ruleset::V13_0, Ruleset::V13_1] {
                let inspection = MultipartFieldInspection::Enforce(rules);
                assert!(inspection.refuses("/items", "bio", text), "{text}");
                assert!(inspection.refuses("/items", text, "bio"), "{text}");
            }
        }
    }
}

#[tokio::test]
async fn a_sentence_that_ends_with_the_colon_passes_where_the_text_ends_there() {
    let text = "We compared Python and JavaScript:";
    let (form, json) = ("application/x-www-form-urlencoded", "application/json");
    for behavior in BEHAVIORS {
        let app = echo_app(behavior);
        let send = |content_type: &str, body: String| {
            let request = Request::post("/items")
                .header(header::CONTENT_TYPE, content_type)
                .body(Body::from(body))
                .unwrap();
            let app = app.clone();
            async move { app.oneshot(request).await.unwrap().status() }
        };
        let value = form_encode(text);
        for (content_type, body) in [
            (form, format!("name=Ana&bio={value}")),
            (form, format!("name=Ana&bio={value}%0D%0A")),
            (
                json,
                serde_json::json!({ "bio": text, "name": "Ana" }).to_string(),
            ),
            ("text/plain", format!("{text}\n- closures\n")),
        ] {
            assert_eq!(
                send(content_type, body.clone()).await,
                StatusCode::OK,
                "{body}"
            );
        }
        // In a form the next field follows the colon, as `&name` would follow
        // the scheme of a URL: the rule stays strict there.
        let followed = format!("bio={value}&name=Ana");
        assert_eq!(send(form, followed).await, StatusCode::FORBIDDEN);
        let query = Request::post(format!("/items?bio={}&page=2", encode(text)))
            .body(Body::empty())
            .unwrap();
        let status = app.clone().oneshot(query).await.unwrap().status();
        assert_eq!(status, StatusCode::FORBIDDEN, "{behavior}");
    }
}

/// The examples of the migration guide and of `security-layers.md`: the
/// decoding rules of `behavior = "13.1"` refuse a value only when its decoded
/// text is a signature, not because it is encoded.
#[tokio::test]
async fn the_13_1_decoding_rules_refuse_only_what_decodes_to_a_signature() {
    let form = |app: Router, value: &str| {
        let request = Request::post("/items")
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(Body::from(format!("site={}&name=Ana", form_encode(value))))
            .unwrap();
        async move { app.oneshot(request).await.unwrap().status() }
    };
    for (value, refused_by_13_1) in [
        ("Tom &#38; Jerry", false),
        ("&#38;", false),
        ("%2520", false),
        ("https://example.com/?q=caf%C3%A9%20menu", false),
        ("&#60;script&#62;", true),
        (
            "https://example.com/?q=%22cats%22%20or%20dogs%20%3D%20love",
            true,
        ),
    ] {
        // 13.0.0 decoded once and read no character reference.
        let status = form(echo_app(BehaviorVersion::V13_0), value).await;
        assert_eq!(status, StatusCode::OK, "{value}");
        let status = form(echo_app(BehaviorVersion::V13_1), value).await;
        assert_eq!(status == StatusCode::FORBIDDEN, refused_by_13_1, "{value}");
        assert!(refused_by_13_1 || status == StatusCode::OK, "{value}");
    }
}

#[tokio::test]
async fn development_reports_nothing_for_the_accepted_text() {
    use crate::config::{Environment, SecurityConfig};
    let router = Router::new().route("/items", post(|body: Bytes| async move { body }));
    let app = crate::security::apply_security_baseline(
        router,
        SecurityConfig::default(),
        Environment::Development,
    )
    .unwrap();
    let send = |text: &str| {
        let token = "false-positive-tests-csrf-token";
        Request::post("/items")
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .header(header::COOKIE, format!("rullst_csrf={token}"))
            .header("x-csrf-token", token)
            .body(Body::from(format!("bio={}", form_encode(text))))
            .unwrap()
    };
    for (text, reported) in [
        ("In JavaScript: use let instead of var", false),
        ("std::thread::sleep(Duration::from_millis(10));", false),
        ("JavaScript: use let instead of var", true),
        ("cd projeto && ls src/", true),
    ] {
        let (status, _, logs) = super::exemption_tests::logged(app.clone(), send(text)).await;
        assert_eq!(status, StatusCode::OK, "{text}");
        assert_eq!(
            logs.contains("the WAF would refuse this request in staging and production"),
            reported,
            "{text}: {logs}"
        );
    }
}
