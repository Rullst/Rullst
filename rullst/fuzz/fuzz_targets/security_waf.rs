#![no_main]

use axum::{
    http::{Request, StatusCode},
    middleware::from_fn,
    routing::get,
    Router,
};
use libfuzzer_sys::fuzz_target;
use rullst::config::BehaviorVersion;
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

/// A probe of one signature class: its name, its percent-encoded text,
/// whether the path rule covers it too, and whether Rullst 13.0.0 refused it
/// (so every `[app] behavior` must).
struct Probe {
    kind: &'static str,
    encoded: String,
    is_traversal: bool,
    refused_by_13_0: bool,
}

fn build_oracle_probe(data: &[u8]) -> Probe {
    let selector = data[0] % 10;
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
        7 => (
            "traversal",
            format!("../../{}", mutate_ascii_case("etc/passwd", mask)),
        ),
        // A MySQL version comment as the separator: every database but a
        // MySQL server of that version reads it as an ordinary comment.
        8 => (
            "sqli-union-version-comment-separator",
            format!(
                "1{ws}{}/*!{}{ws}{}*/{}{ws}pw",
                mutate_ascii_case("union", mask),
                u32::from(data.get(2).copied().unwrap_or(0)) * 391,
                ascii_pad(data.get(3..11).unwrap_or(&[])),
                mutate_ascii_case("select", mask),
            ),
        ),
        // A numeric character reference as a browser reads it: leading
        // zeros, and a `;` that may be missing after decimal digits.
        _ => {
            let zeros = "0".repeat(usize::from(data.get(2).copied().unwrap_or(0) % 13));
            let reference = match data.get(3).copied().unwrap_or(0) % 3 {
                0 => format!("&#{zeros}106;"),
                1 => format!("&#{zeros}106"),
                _ => format!("&#x{zeros}6a;"),
            };
            (
                "xss-ascii-entity-zeros-or-no-semicolon",
                format!(
                    "{}{}alert(1)",
                    mutate_ascii_case(&reference, mask),
                    mutate_ascii_case("avascript:", mask),
                ),
            )
        }
    };

    let probe = format!("{pad} {raw_payload} {pad}");
    let once = urlencoding::encode(&probe).into_owned();
    let encoded = if double_encode {
        urlencoding::encode(&once).into_owned()
    } else {
        once
    };
    Probe {
        kind,
        encoded,
        is_traversal: selector == 7,
        // 13.0.0 decoded once, erased every closed comment and matched
        // `<script`, `onload=` (selector 5) and the traversal signatures.
        refused_by_13_0: !double_encode && matches!(selector, 1 | 2 | 5 | 7 | 8),
    }
}

fuzz_target!(|data: &[u8]| {
    // The oracle's classes are the rules of `[app] behavior = "13.1"`; what
    // 13.0.0 already refused must also be refused without that setting.
    let app = |behavior: BehaviorVersion| {
        Router::new()
            .route("/", get(|| async { "OK" }))
            .route("/files/{*rest}", get(|| async { "OK" }))
            .route_layer(from_fn(waf_middleware))
            .layer(axum::Extension(behavior))
    };

    runtime().block_on(async {
        // 1. Panic-freedom and bounded execution on arbitrary UTF-8 query payloads.
        if let Ok(s) = std::str::from_utf8(data) {
            let uri = format!("/?q={}", urlencoding::encode(s));
            for behavior in [BehaviorVersion::V13_0, BehaviorVersion::V13_1] {
                if let Ok(req) = Request::builder().uri(&uri).body(axum::body::Body::empty()) {
                    let _ = app(behavior).oneshot(req).await;
                }
            }
        }

        // 2. Security bypass oracle: guaranteed Core WAF signature classes under
        // fuzzer-mutated case, whitespace, MySQL comments, ASCII entities, padding,
        // and single/double percent-encoding must never slip past with 200 OK.
        if !data.is_empty() {
            let probe = build_oracle_probe(data);
            let kind = probe.kind;
            let mut uris = vec![format!("/?q={}", probe.encoded)];
            if probe.is_traversal {
                uris.push(format!("/files/{}", probe.encoded));
            }
            for uri in uris {
                for behavior in [BehaviorVersion::V13_0, BehaviorVersion::V13_1] {
                    if behavior == BehaviorVersion::V13_0 && !probe.refused_by_13_0 {
                        continue;
                    }
                    if let Ok(req) = Request::builder().uri(&uri).body(axum::body::Body::empty()) {
                        if let Ok(resp) = app(behavior).oneshot(req).await {
                            assert_eq!(
                                resp.status(),
                                StatusCode::FORBIDDEN,
                                "Core WAF bypass under behavior {behavior} for class `{kind}` with uri `{uri}`"
                            );
                        }
                    }
                }
            }
        }
    });
});
