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
/// whether the path rule covers it too, whether Rullst 13.0.0 refused it
/// (so every `[app] behavior` must), and whether it is text that no
/// behavior may refuse.
struct Probe {
    kind: &'static str,
    encoded: String,
    is_traversal: bool,
    refused_by_13_0: bool,
    passes: bool,
}

/// What may stand before `javascript:` where a browser reads a URL scheme,
/// or where the WAF does not read a sentence: a delimiter, a line break or a
/// tab that starts a value, a digit, a word without a space, and characters
/// that are neither letters nor ASCII spaces.
const BEFORE_SCHEME: &[&str] = &[
    "\"",
    "'",
    "=",
    "(",
    "<a href=",
    "url(",
    ">",
    ";",
    ",",
    ":",
    "\n",
    "\t",
    "\r\n",
    "x\t",
    "x\n",
    "0 ",
    "9  ",
    "x",
    "_ ",
    "- ",
    ". ",
    ") ",
    "] ",
    "! ",
    "? ",
    "* ",
    "/ ",
    "\u{1}",
    "x\u{b}",
    "x\u{a0}",
    "x\u{a0} ",
    "x\u{2028}",
    "x\u{2029} ",
    "x\u{85} ",
    "x\u{200b} ",
    "x\u{3000}",
];

/// Arguments that leave `sleep(` a database delay.
const SLEEP_ARGUMENTS: &[&str] = &[
    "5",
    "0x5",
    "1+1",
    "if(1=1,5,0)",
    "(select 5)",
    "@a",
    "delay",
    "duration",
    "duration::numeric(5,2)",
    "duration::from_secs",
    "duration::from_(1)",
    " duration::from_secs(1)",
    "duration::from_secs (1)",
    "duration ::from_secs(1)",
    "duration:: from_secs(1)",
    "x::duration::from_secs(1)",
    "chrono::duration::from_secs(1)",
    "5)-- duration::from_secs(1",
];

/// Ordinary text that 13.0.0 refused and that passes since 13.1.0 under
/// every behavior: a sentence with `JavaScript:` after a word and spaces,
/// and Rust source that sleeps for a `Duration`.
fn accepted_text(selector: u8, data: &[u8], mask: &[u8]) -> (&'static str, String) {
    let pick = |at: usize, options: &[&'static str]| {
        options[usize::from(data.get(at).copied().unwrap_or(0)) % options.len()]
    };
    if selector == 12 {
        let word = pick(
            2,
            &["In", "Aprenda", "com", "and", "caf\u{e9}", "\u{fc}ber", "x"],
        );
        let spaces = pick(3, &[" ", "  ", "   "]);
        let rest = pick(
            4,
            &[" use let", "\nuse let", "\tuse let", "\r\n- let", " ", ""],
        );
        (
            "prose-script-scheme",
            format!(
                "{word}{spaces}{}{rest}",
                mutate_ascii_case("javascript:", mask)
            ),
        )
    } else {
        let call = pick(2, &["std::thread::", "thread::", "tokio::time::", ""]);
        let path = pick(
            3,
            &["", "time::", "std::time::", "core::time::", "tokio::time::"],
        );
        let unit = pick(
            4,
            &["secs", "millis", "micros", "nanos", "secs_f32", "secs_f64"],
        );
        let tail = pick(5, &[";", ".await;", ""]);
        (
            "rust-sleep-duration",
            format!(
                "{call}sleep({path}{}({})){tail}",
                mutate_ascii_case(&format!("Duration::from_{unit}"), mask),
                data.get(6).copied().unwrap_or(0),
            ),
        )
    }
}

fn build_oracle_probe(data: &[u8]) -> Probe {
    let selector = data[0] % 14;
    let double_encode = (data[0] & 0x80) != 0;
    let mask = data.get(1..17).unwrap_or(data);
    let pad = ascii_pad(data.get(17..).unwrap_or(&[]));
    let ws = match data.get(1).copied().unwrap_or(0) % 4 {
        0 => " ",
        1 => "\t",
        2 => "  \n ",
        _ => "\t ",
    };

    if selector >= 12 {
        // No padding: random words around the text could be a signature.
        let (kind, text) = accepted_text(selector, data, mask);
        let once = urlencoding::encode(&text).into_owned();
        let encoded = if double_encode {
            urlencoding::encode(&once).into_owned()
        } else {
            once
        };
        return Probe {
            kind,
            encoded,
            is_traversal: false,
            refused_by_13_0: false,
            passes: true,
        };
    }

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
        // `javascript:` after anything but a word and spaces, and with
        // optional whitespace before the script.
        10 => {
            let before = usize::from(data.get(2).copied().unwrap_or(0)) % BEFORE_SCHEME.len();
            (
                "xss-script-scheme-context",
                format!(
                    "{}{}{ws}alert(1)",
                    BEFORE_SCHEME[before],
                    mutate_ascii_case("javascript:", mask),
                ),
            )
        }
        // `sleep(` with an argument that is not a Rust `Duration`.
        11 => {
            let argument = usize::from(data.get(2).copied().unwrap_or(0)) % SLEEP_ARGUMENTS.len();
            (
                "sqli-sleep",
                format!(
                    "1{ws}and{ws}{}{})",
                    mutate_ascii_case("sleep(", mask),
                    mutate_ascii_case(SLEEP_ARGUMENTS[argument], mask),
                ),
            )
        }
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
        // `<script`, `onload=` (selector 5), the traversal signatures,
        // `javascript:` and `sleep(`.
        refused_by_13_0: !double_encode && matches!(selector, 1 | 2 | 5 | 7 | 8 | 10 | 11),
        passes: false,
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
                    if behavior == BehaviorVersion::V13_0
                        && !probe.refused_by_13_0
                        && !probe.passes
                    {
                        continue;
                    }
                    if let Ok(req) = Request::builder().uri(&uri).body(axum::body::Body::empty()) {
                        if let Ok(resp) = app(behavior).oneshot(req).await {
                            if probe.passes {
                                // 3. Ordinary text the narrowed signatures
                                // must not refuse under any behavior.
                                assert_eq!(
                                    resp.status(),
                                    StatusCode::OK,
                                    "Core WAF false positive under behavior {behavior} for class `{kind}` with uri `{uri}`"
                                );
                                continue;
                            }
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
