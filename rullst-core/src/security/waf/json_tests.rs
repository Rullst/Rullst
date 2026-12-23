//! JSON bodies: the strings a tolerant reader finds in text that
//! `serde_json::Value` refuses, and that they are inspected decoded.

#![allow(clippy::unwrap_used)]

use super::super::text::contains_malicious_pattern;
use super::*;

/// The body rules without an exempt field, which `fields_tests` covers.
fn json_contains_malicious_pattern(payload: &str, rules: Ruleset) -> bool {
    super::json_contains_malicious_pattern(payload, rules, &[])
}

/// The strings [`any_string`] finds in `text`, decoded, in order.
fn strings(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    assert!(!any_string(text, |string| {
        found.push(string.to_owned());
        false
    }));
    found
}

/// A backslash escape, written without the literal sequence in this file.
fn unicode(hex: &str) -> String {
    format!("\\u{hex}")
}

/// The keys and strings of a parsed document, in document order.
fn value_strings(value: &serde_json::Value, out: &mut Vec<String>) {
    match value {
        serde_json::Value::String(text) => out.push(text.clone()),
        serde_json::Value::Array(items) => items.iter().for_each(|item| value_strings(item, out)),
        serde_json::Value::Object(fields) => {
            for (key, field) in fields {
                out.push(key.clone());
                value_strings(field, out);
            }
        }
        _ => {}
    }
}

#[test]
fn the_strings_of_a_valid_document_are_the_ones_serde_json_reads() {
    let escapes = format!(
        r#"{{"a":"q\"b\\c\/d\be\ff\ng\rh\ti","{lt}k{gt}":["{pair}", "{nul}{snowman}", ""]}}"#,
        lt = unicode("003C"),
        gt = unicode("003e"),
        pair = format_args!("{}{}", unicode("d83d"), unicode("DE00")),
        nul = unicode("0000"),
        snowman = unicode("2603"),
    );
    for document in [
        r#"{"name":"Ana","tags":["a","b"],"n":1,"ok":true,"none":null}"#,
        r#"["caf\u00e9 \u00C9","日本語","a\\","\\\"","x\\u0041"]"#,
        r#"{"deep":[[{"q":"1 union all select pw"}]],"empty":{}}"#,
        r#" "just a string" "#,
        // The first and the last supplementary characters, as pairs.
        r#"["\ud800\udc00","\udbff\udfff","\ud83d\ude00 smile"]"#,
        escapes.as_str(),
    ] {
        let value: serde_json::Value = serde_json::from_str(document).unwrap();
        let mut expected = Vec::new();
        value_strings(&value, &mut expected);
        // `Value` keeps the keys of an object sorted; the text has its order.
        let mut found = strings(document);
        expected.sort();
        found.sort();
        assert_eq!(found, expected, "{document}");
    }
}

#[test]
fn surrogates_without_a_pair_become_the_replacement_character() {
    let replacement = "\u{fffd}";
    for (text, expected) in [
        // A lone high surrogate, a lone low one, and a high one before
        // something that is no low surrogate.
        (r#""\ud800""#, replacement.to_owned()),
        (r#""\udbff!""#, format!("{replacement}!")),
        (r#""\udc00""#, replacement.to_owned()),
        (r#""\udfff""#, replacement.to_owned()),
        (r#""\ud800\u0041""#, format!("{replacement}A")),
        (r#""\ud800\ud800""#, format!("{replacement}{replacement}")),
        (r#""\ud800\udbff""#, format!("{replacement}{replacement}")),
        (r#""\ud800\ue000""#, format!("{replacement}\u{e000}")),
        (r#""\ud800\n""#, format!("{replacement}\n")),
        (r#""\ud800\u12""#, format!("{replacement}\\u12")),
        // Not surrogates: the code units on either side of the range.
        (r#""\ud7ff\udc00""#, format!("\u{d7ff}{replacement}")),
        (r#""\ue000""#, "\u{e000}".to_owned()),
    ] {
        assert_eq!(strings(text), [expected], "{text}");
    }
}

#[test]
fn what_is_not_an_escape_keeps_its_backslash() {
    for (text, expected) in [
        (r#""a\xb""#, &[r"a\xb"][..]),
        (r#""\u12g4z""#, &[r"\u12g4z"]),
        (r#""\u+123""#, &[r"\u+123"]),
        (r#""\u00""#, &[r"\u00"]),
        (r#""caf\é""#, &["caf\\\u{e9}"]),
        (r#""\ué000""#, &["\\u\u{e9}000"]),
        // A string that the text ends inside, and one ending on a backslash.
        (r#"{"q":"1; drop"#, &["q", "1; drop"]),
        (r#""ab\"#, &["ab\\"]),
        (r#""ab\u"#, &["ab\\u"]),
        // Text between strings is skipped, whatever it is.
        (r#"x "a" 1e999 "b" ]]] "c"#, &["a", "b", "c"]),
        ("no strings at all", &[]),
        ("", &[]),
    ] {
        assert_eq!(strings(text), expected, "{text}");
    }
}

#[test]
fn any_string_stops_at_the_first_one_refused() {
    let mut seen = Vec::new();
    assert!(any_string(r#"["a","b","c"]"#, |string| {
        seen.push(string.to_owned());
        string == "b"
    }));
    assert_eq!(seen, ["a", "b"]);
}

/// Bodies that `serde_json::Value` refuses and a typed handler reads, since
/// the part `Value` refuses sits in a field the handler ignores.
fn unparsed_bodies(payload: &str) -> Vec<String> {
    vec![
        format!(r#"{{"n":1e999,"body":"{payload}"}}"#),
        format!(r#"{{"n":"\ud800","body":"{payload}"}}"#),
        format!(
            r#"{{"n":{}1{},"body":"{payload}"}}"#,
            "[".repeat(200),
            "]".repeat(200)
        ),
    ]
}

#[derive(serde::Deserialize)]
struct Comment {
    body: String,
}

#[test]
fn an_escaped_payload_beside_what_value_cannot_parse_is_refused() {
    let script = format!("{}script{}alert(1)", unicode("003c"), unicode("003E"));
    let quote = unicode("0027");
    let breakout = format!("{quote} or {quote}1{quote}={quote}1");
    let command = format!(
        "x{} cat {slash}tmp{slash}a",
        unicode("003b"),
        slash = unicode("002F")
    );
    for (payload, decoded) in [
        (script.as_str(), "<script>alert(1)"),
        (breakout.as_str(), "' or '1'='1"),
        (command.as_str(), "x; cat /tmp/a"),
    ] {
        for body in unparsed_bodies(payload) {
            assert!(serde_json::from_str::<serde_json::Value>(&body).is_err());
            let typed: Comment = serde_json::from_str(&body).unwrap();
            assert_eq!(typed.body, decoded);
            for rules in [Ruleset::V13_0, Ruleset::V13_1] {
                // The raw text shows no signature: 13.0.0 passed it on.
                assert!(!contains_malicious_pattern(&body, rules), "{body}");
                assert!(json_contains_malicious_pattern(&body, rules), "{body}");
            }
        }
    }
    // A second document after the first, which a streaming reader accepts.
    let concatenated = format!(r#"{{"a":1}} {{"body":"{script}"}}"#);
    assert!(serde_json::from_str::<serde_json::Value>(&concatenated).is_err());
    assert!(json_contains_malicious_pattern(
        &concatenated,
        Ruleset::V13_0
    ));
}

#[test]
fn an_unparsed_body_without_a_signature_passes_and_the_raw_text_is_still_checked() {
    for rules in [Ruleset::V13_0, Ruleset::V13_1] {
        for body in unparsed_bodies("please select an option")
            .iter()
            .map(String::as_str)
            .chain([
                "",
                " ",
                "not json",
                r#"{"a":1} {"b":"two documents"}"#,
                r#"{"op":"or","note":"truncated"#,
            ])
        {
            assert!(serde_json::from_str::<serde_json::Value>(body).is_err());
            assert!(!json_contains_malicious_pattern(body, rules), "{body}");
        }
        // As in 13.0.0, text that is not JSON is inspected as a whole, where
        // a signature may span what would be several strings.
        for body in [
            r#"{"q":"1; drop table users""#,
            r#"{"a":"x'","b":"--" "#,
            "1 union select pw",
        ] {
            assert!(serde_json::from_str::<serde_json::Value>(body).is_err());
            assert!(json_contains_malicious_pattern(body, rules), "{body}");
        }
    }
    // Only the 13.1 rules know this signature, in a string as elsewhere.
    let svg = unparsed_bodies(&format!("{}svg{}", unicode("003c"), unicode("003e")));
    for body in &svg {
        assert!(!json_contains_malicious_pattern(body, Ruleset::V13_0));
        assert!(json_contains_malicious_pattern(body, Ruleset::V13_1));
    }
}

#[test]
fn string_inspection_is_linear_on_adversarial_text() {
    let scale = std::env::var("RULLST_TEST_TIME_SCALE")
        .ok()
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(1)
        .clamp(1, 100);
    let budget = std::time::Duration::from_secs(5) * scale;
    for unit in ["\"", "\\\"", "\"\\", "\\u", "\"\\ud800", "\"a\" "] {
        // An unbalanced bracket keeps `Value` from parsing any of them.
        let text = format!("]{}", unit.repeat(1024 * 1024 / unit.len()));
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(json_contains_malicious_pattern(&text, Ruleset::V13_1));
        });
        assert!(
            receiver.recv_timeout(budget).is_ok(),
            "{unit:?} took longer than {budget:?}"
        );
    }
}

#[tokio::test]
async fn the_middleware_refuses_an_escaped_payload_in_an_unparsed_json_body() {
    use axum::{Router, body::Body, http::Request, http::StatusCode, http::header, routing::post};
    use tower::ServiceExt;

    let script = format!("{}script{}alert(1)", unicode("003C"), unicode("003E"));
    for behavior in [
        crate::config::BehaviorVersion::V13_0,
        crate::config::BehaviorVersion::V13_1,
    ] {
        let app = Router::new()
            .route(
                "/items",
                post(|body: axum::body::Bytes| async move { body }),
            )
            .layer(axum::middleware::from_fn(super::super::waf_middleware))
            .layer(axum::Extension(behavior));
        let status = |content_type: &'static str, body: String| {
            let request = Request::post("/items")
                .header(header::CONTENT_TYPE, content_type)
                .body(Body::from(body))
                .unwrap();
            let app = app.clone();
            async move { app.oneshot(request).await.unwrap().status() }
        };
        for body in unparsed_bodies(&script) {
            assert_eq!(
                status("application/json", body.clone()).await,
                StatusCode::FORBIDDEN,
                "{behavior}: {body}"
            );
            assert_eq!(
                status("application/problem+json", body.clone()).await,
                StatusCode::FORBIDDEN
            );
            // Only a JSON body has JSON strings: as text, it is its bytes.
            assert_eq!(status("text/plain", body).await, StatusCode::OK);
        }
        for body in unparsed_bodies("please select an option") {
            assert_eq!(status("application/json", body).await, StatusCode::OK);
        }
        assert_eq!(
            status("application/json", String::new()).await,
            StatusCode::OK
        );
    }
}

/// Every string of a body draws on one budget: many short ones cannot each
/// spend what a short text is granted.
#[test]
fn the_strings_of_a_body_share_one_budget() {
    let string = format!("{}\\n{}", ";insert u(#".repeat(20), "a,".repeat(40));
    let body = |strings: usize| format!("[{}\"\"]", format!("\"{string}\",").repeat(strings));
    for rules in [Ruleset::V13_0, Ruleset::V13_1] {
        assert!(
            !json_contains_malicious_pattern(&body(1), rules),
            "{rules:?}"
        );
        assert_eq!(
            json_contains_malicious_pattern(&body(1_000), rules),
            rules == Ruleset::V13_1,
            "{rules:?}"
        );
    }
}

/// Text that is no document is read as a whole and string by string, for one
/// budget: each reading of this one takes more than half of it.
#[test]
fn both_readings_of_a_broken_document_share_one_budget() {
    let string = format!("{}\n{}", ";insert u(#".repeat(20), "a,".repeat(40));
    let text = format!("\"{string}\"");
    assert!(!contains_malicious_pattern(&text, Ruleset::V13_1));
    assert!(json_contains_malicious_pattern(&text, Ruleset::V13_1));
    assert!(!json_contains_malicious_pattern(&text, Ruleset::V13_0));
}
