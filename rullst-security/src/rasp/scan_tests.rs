//! The one-pass scan against the signature-by-signature scan it replaced.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::signatures::{ATTACK_PATTERNS, has_shell_command, matches_one_by_one};
use super::*;
use rand::{RngExt as _, SeedableRng as _, rngs::StdRng, seq::IndexedRandom as _};
use std::time::{Duration, Instant};

/// `inspect_value` as 13.0.0 computed it.
fn reference_value(payload: &str, is_user_agent: bool) -> bool {
    let matches = |text: &str| has_shell_command(text) || matches_one_by_one(text, is_user_agent);
    let decoded = decode_percent_once(payload);
    matches(payload) || (decoded != payload && matches(&decoded))
}

fn reference_json(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::String(value) => reference_value(value, false),
        serde_json::Value::Array(values) => values.iter().any(reference_json),
        serde_json::Value::Object(values) => values
            .iter()
            .any(|(key, value)| reference_value(key, false) || reference_json(value)),
        _ => false,
    }
}

/// `inspect_body` of a JSON body as 13.0.0 computed it.
fn reference_json_body(payload: &str) -> bool {
    reference_value(payload, false)
        || serde_json::from_str(payload).is_ok_and(|value| reference_json(&value))
}

#[test]
fn every_signature_is_found_in_any_letter_case_and_place() {
    for pattern in ATTACK_PATTERNS {
        for text in [
            (*pattern).to_string(),
            pattern.to_ascii_uppercase(),
            format!("é {pattern}é"),
        ] {
            assert!(RaspInspector::inspect_text(&text), "{text:?}");
        }
        let cut = &pattern[..pattern.len() - 1];
        assert_eq!(
            RaspInspector::inspect_text(cut),
            reference_value(cut, false),
            "{cut:?}"
        );
    }
}

#[test]
fn verdicts_equal_the_scan_of_each_signature() {
    let mut pieces: Vec<String> = vec![
        "a",
        " ",
        "+",
        "%",
        "%2",
        "%20",
        "%27",
        "%3b",
        "%2f",
        "%5C",
        "| sh",
        "| shop",
        "; cat ",
        "; cat /x",
        "food",
        "/",
        ".",
        "\"",
        "\\",
        "\\u002e",
        "\\/",
        "é",
        "PowerShell/7.4.1",
        "Windows",
        "\t",
        "7",
    ]
    .into_iter()
    .map(str::to_string)
    .collect();
    for pattern in ATTACK_PATTERNS {
        let middle = pattern.len() / 2;
        pieces.push(pattern[..middle].to_string());
        pieces.push(pattern[middle..].to_ascii_uppercase());
        pieces.push((*pattern).to_string());
    }
    let mut rng = StdRng::seed_from_u64(13);
    let (mut refused, mut passed, mut only_as_json) = (0, 0, 0);
    for _ in 0..60_000 {
        let text: String = (0..rng.random_range(1..5))
            .map(|_| pieces.choose(&mut rng).unwrap().as_str())
            .collect();
        for is_user_agent in [false, true] {
            let expected = reference_value(&text, is_user_agent);
            assert_eq!(inspect_value(&text, is_user_agent), expected, "{text:?}");
            if expected {
                refused += 1;
            } else {
                passed += 1;
            }
        }
        for body in [
            format!("[\"{text}\"]"),
            format!("{{\"{text}\":1}}"),
            serde_json::json!([text]).to_string(),
        ] {
            let expected = reference_json_body(&body);
            assert_eq!(
                RaspInspector::inspect_body(&body, "application/json"),
                expected,
                "{body:?}"
            );
            only_as_json += usize::from(expected && !reference_value(&body, false));
        }
    }
    assert!(refused > 10_000 && passed > 10_000, "{refused} {passed}");
    assert!(only_as_json > 100, "{only_as_json}");
}

/// Bodies of about one mebibyte that no signature matches.
fn bodies() -> Vec<(&'static str, String)> {
    let strings = |unit: &str| {
        format!(
            "[{}\"\"]",
            format!("\"{unit}\",").repeat(1_000_000 / (unit.len() + 3))
        )
    };
    vec![
        ("strings with '+'", strings("a+b")),
        ("strings with an escape", strings("a+b \\n c")),
        (
            "one string",
            format!("[\"{}\"]", "lorem ipsum + dolor ".repeat(50_000)),
        ),
        ("semicolons", format!("[\"{}\"]", ";+".repeat(500_000))),
        ("dots", format!("[\"{}\"]", "..+".repeat(330_000))),
    ]
}

/// `cargo test -p rullst-security --release --lib rasp_scan_cost -- --ignored --nocapture`
#[test]
#[ignore = "a measurement, not a check"]
fn rasp_scan_cost_before_and_after() {
    for (name, body) in bodies() {
        let median = |inspect: &dyn Fn() -> bool| {
            let mut times: Vec<Duration> = (0..9)
                .map(|_| {
                    let start = Instant::now();
                    assert!(!std::hint::black_box(inspect()));
                    start.elapsed()
                })
                .collect();
            times.sort_unstable();
            times[4]
        };
        let before = median(&|| reference_json_body(&body));
        let after = median(&|| RaspInspector::inspect_body(&body, "application/json"));
        println!(
            "{name}: {} bytes, before {before:?}, after {after:?}",
            body.len()
        );
    }
}
