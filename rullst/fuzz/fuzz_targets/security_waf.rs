#![no_main]

use axum::{
    http::{Request, StatusCode},
    middleware::from_fn,
    routing::get,
    Router,
};
use libfuzzer_sys::fuzz_target;
use rullst::security::waf_middleware;
use std::sync::OnceLock;
use tower::ServiceExt;

fn runtime() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("fuzz tokio runtime")
    })
}

fn mutate_ascii_case(text: &str, mask: &[u8]) -> String {
    text.bytes()
        .enumerate()
        .map(|(idx, byte)| {
            let flip = mask.get(idx % mask.len().max(1)).copied().unwrap_or(0) & 1 == 1;
            if flip && byte.is_ascii_alphabetic() {
                byte.to_ascii_uppercase() as char
            } else {
                byte as char
            }
        })
        .collect()
}

fn ascii_pad(bytes: &[u8]) -> String {
    bytes
        .iter()
        .take(32)
        .map(|&b| match b % 37 {
            0..=25 => (b'a' + (b % 26)) as char,
            26..=35 => (b'0' + (b % 10)) as char,
            _ => ' ',
        })
        .collect()
}

fn build_oracle_probe(data: &[u8]) -> (&'static str, String, bool) {
    let selector = data[0] % 8;
    let double_encode = (data[0] & 0x80) != 0;
    let mask = data.get(1..17).unwrap_or(data);
    let pad = ascii_pad(data.get(17..).unwrap_or(&[]));
    let ws = match data.get(1).copied().unwrap_or(0) % 4 {
        0 => " ",
        1 => "\t",
        2 => "  \n ",
        _ => "\t ",
    };

    let (kind, raw_payload) = match selector {
        0 => (
            "sqli-union-mysql-comment",
            format!(
                "1{ws}/*!50000{ws}{}*//*!50000{ws}{}*/{ws}1",
                mutate_ascii_case("union", mask),
                mutate_ascii_case("select", mask),
            ),
        ),
        1 => (
            "sqli-union-comment",
            format!(
                "1{ws}{}/**/{}{ws}pw",
                mutate_ascii_case("union", mask),
                mutate_ascii_case("select", mask),
            ),
        ),
        2 => (
            "xss-script",
            format!("<{}>alert(1)</script>", mutate_ascii_case("script", mask)),
        ),
        3 => (
            "xss-event-handler-whitespace",
            format!(
                "<img src=x {}{ws}={ws}alert(1)>",
                mutate_ascii_case("onerror", mask),
            ),
        ),
        4 => (
            "xss-onfocus-whitespace",
            format!(
                "<input {}{ws}={ws}alert(1)>",
                mutate_ascii_case("onfocus", mask),
            ),
        ),
        5 => (
            "xss-svg",
            format!(
                "<{}/{}=alert(1)>",
                mutate_ascii_case("svg", mask),
                mutate_ascii_case("onload", mask),
            ),
        ),
        6 => (
            "xss-ascii-entity",
            format!("&#106;{}alert(1)", mutate_ascii_case("avascript:", mask),),
        ),
        _ => (
            "traversal",
            format!("../../{}", mutate_ascii_case("etc/passwd", mask)),
        ),
    };

    let probe = format!("{pad} {raw_payload} {pad}");
    let once = urlencoding::encode(&probe).into_owned();
    let encoded = if double_encode {
        urlencoding::encode(&once).into_owned()
    } else {
        once
    };
    (kind, encoded, selector == 7)
}

fuzz_target!(|data: &[u8]| {
    let app = Router::new()
        .route("/", get(|| async { "OK" }))
        .route("/files/{*rest}", get(|| async { "OK" }))
        .route_layer(from_fn(waf_middleware));

    runtime().block_on(async {
        // 1. Panic-freedom and bounded execution on arbitrary UTF-8 query payloads.
        if let Ok(s) = std::str::from_utf8(data) {
            let uri = format!("/?q={}", urlencoding::encode(s));
            if let Ok(req) = Request::builder().uri(&uri).body(axum::body::Body::empty()) {
                let _ = app.clone().oneshot(req).await;
            }
        }

        // 2. Security bypass oracle: guaranteed Core WAF signature classes under
        // fuzzer-mutated case, whitespace, MySQL comments, ASCII entities, padding,
        // and single/double percent-encoding must never slip past with 200 OK.
        if !data.is_empty() {
            let (kind, encoded, is_traversal) = build_oracle_probe(data);
            let uri = format!("/?q={encoded}");
            if let Ok(req) = Request::builder().uri(&uri).body(axum::body::Body::empty()) {
                if let Ok(resp) = app.clone().oneshot(req).await {
                    assert_eq!(
                        resp.status(),
                        StatusCode::FORBIDDEN,
                        "Core WAF query bypass for class `{kind}` with uri `{uri}`"
                    );
                }
            }
            if is_traversal {
                let path_uri = format!("/files/{encoded}");
                if let Ok(req) = Request::builder()
                    .uri(&path_uri)
                    .body(axum::body::Body::empty())
                {
                    if let Ok(resp) = app.oneshot(req).await {
                        assert_eq!(
                            resp.status(),
                            StatusCode::FORBIDDEN,
                            "Core WAF path traversal bypass for uri `{path_uri}`"
                        );
                    }
                }
            }
        }
    });
});
