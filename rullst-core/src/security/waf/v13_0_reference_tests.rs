//! Differential tests against Rullst 13.0.0: without `[app] behavior = "13.1"`
//! the WAF decides as 13.0.0 did, and with it nothing 13.0.0 refused passes.
//!
//! The reference is the detector of the `v13.0.0` tag (`v13_0_detect_tests`,
//! a verbatim copy) under the three callers of that tag's `waf.rs`, copied
//! below. `url_decode` is the current one: it has not changed since 13.0.0.

#[path = "v13_0_detect_tests.rs"]
mod v13_0_detect;

use super::text::{PATH_TRAVERSAL_PATTERNS, url_decode};
use super::*;

/// `contains_malicious_pattern` of 13.0.0.
fn contains_malicious_pattern_13_0(payload: &str) -> bool {
    let payload_decoded = url_decode(payload);
    let payload_lower = payload_decoded.to_lowercase();
    PATH_TRAVERSAL_PATTERNS
        .iter()
        .any(|pattern| payload_lower.contains(pattern))
        || v13_0_detect::is_injection(&payload_lower)
}

/// `json_contains_malicious_pattern` of 13.0.0.
fn json_contains_malicious_pattern_13_0(payload: &str) -> bool {
    let Ok(document) = serde_json::from_str::<serde_json::Value>(payload) else {
        return contains_malicious_pattern_13_0(payload);
    };
    let mut pending = vec![&document];
    while let Some(value) = pending.pop() {
        match value {
            serde_json::Value::String(text) if contains_malicious_pattern_13_0(text) => {
                return true;
            }
            serde_json::Value::Array(items) => pending.extend(items),
            serde_json::Value::Object(fields) => {
                for (key, field) in fields {
                    if contains_malicious_pattern_13_0(key) {
                        return true;
                    }
                    pending.push(field);
                }
            }
            _ => {}
        }
    }
    false
}

/// `path_contains_traversal` of 13.0.0, without its plain-ASCII shortcut.
fn path_contains_traversal_13_0(path: &str) -> bool {
    let decoded = url_decode(path).to_lowercase();
    PATH_TRAVERSAL_PATTERNS
        .iter()
        .any(|pattern| decoded.contains(pattern))
}

/// Pieces of injection probes, of the encodings that hide them and of
/// ordinary text; the corpus joins them in every order.
const FRAGMENTS: &[&str] = &[
    " ",
    "\t",
    "\n",
    "+",
    "a",
    "x",
    "1",
    "b",
    "_",
    ".",
    ",",
    "*",
    "@",
    "(",
    ")",
    "=",
    " =",
    "= ",
    "<",
    ">",
    "/",
    "\\",
    ":",
    "!",
    "-",
    "--",
    "#",
    ";",
    "|",
    "`",
    "&",
    "&&",
    "$(",
    "'",
    "\"",
    "%",
    "\u{e9}",
    "\u{212a}",
    "union",
    "UNION",
    "select",
    "SeLeCt",
    " all ",
    " or ",
    " and ",
    "like",
    "1=1",
    "drop",
    " table",
    "delete",
    " from",
    "insert",
    " into",
    "update",
    " set",
    "exec",
    "sleep(",
    "information_schema",
    "@@version",
    "into outfile",
    "cat",
    "id",
    "sh",
    "ls",
    "curl",
    "/bin/",
    "<script",
    "<SCRIPT",
    "javascript:",
    "document.cookie",
    "onload",
    "onerror",
    "ONLOAD",
    "onfocus",
    "onmouseover",
    "<svg",
    "<SVG",
    "svg",
    "/*",
    "*/",
    "/**/",
    "/*!",
    "/*!50000",
    "/*!50000 ",
    "&#",
    "&#x",
    "&#106;",
    "&#106",
    "&#x6a;",
    "&#60;",
    "&#0000000060;",
    "&#39;",
    "&#34",
    "../",
    "..\\",
    "..",
    "/etc/passwd",
    "win.ini",
    "%20",
    "%27",
    "%22",
    "%3c",
    "%3C",
    "%3e",
    "%3d",
    "%3b",
    "%2f",
    "%2e",
    "%2e%2e%2f",
    "%5c",
    "%25",
    "%2520",
    "%2527",
    "%253c",
    "%253e",
    "%253d",
    "%252e",
    "%252f",
    "%2526%2523",
    "%26%23",
    "%2f%2a",
    "%2a%2f",
    "%0a",
    "%09",
    "%c3%a9",
    "%ff",
    "%2",
    "%zz",
    "\\u0027",
    "\\u003C",
    "\\u003B",
    "\\",
    "{",
    "}",
    "[",
    "]",
];

/// The corpus: every fragment, every pair of fragments, and pseudo-random
/// sequences of three to eight of them (a fixed xorshift sequence).
pub(super) fn corpus() -> Vec<String> {
    let mut texts: Vec<String> = FRAGMENTS.iter().map(|text| (*text).to_owned()).collect();
    for first in FRAGMENTS {
        for second in FRAGMENTS {
            texts.push(format!("{first}{second}"));
        }
    }
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    let mut next = |bound: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        usize::try_from(state % u64::try_from(bound).unwrap()).unwrap()
    };
    for _ in 0..20_000 {
        let length = 3 + next(6);
        texts.push(
            (0..length)
                .map(|_| FRAGMENTS[next(FRAGMENTS.len())])
                .collect(),
        );
    }
    texts
}

#[test]
fn the_13_0_rules_decide_as_13_0_did_and_the_13_1_rules_refuse_no_less() {
    let (mut refused_by_13_0, mut added_by_13_1) = (0_usize, 0_usize);
    let corpus = corpus();
    for text in &corpus {
        let reference = contains_malicious_pattern_13_0(text);
        assert_eq!(
            contains_malicious_pattern(text, Ruleset::V13_0),
            reference,
            "the 13.0 rules decide otherwise than 13.0.0 on {text:?}"
        );
        let with_13_1 = contains_malicious_pattern(text, Ruleset::V13_1);
        assert!(
            with_13_1 || !reference,
            "the 13.1 rules accept what 13.0.0 refused: {text:?}"
        );
        refused_by_13_0 += usize::from(reference);
        added_by_13_1 += usize::from(with_13_1 && !reference);
    }
    // The corpus exercises both sides of each comparison.
    println!(
        "{} texts: 13.0.0 refuses {refused_by_13_0}, the 13.1 rules {added_by_13_1} more",
        corpus.len()
    );
    assert!(refused_by_13_0 > 1_000, "{refused_by_13_0}");
    assert!(corpus.len() - refused_by_13_0 > 1_000, "{refused_by_13_0}");
    assert!(added_by_13_1 > 500, "{added_by_13_1}");
}

#[test]
fn the_path_is_decoded_once_by_the_13_0_rules() {
    let mut added_by_13_1 = 0_usize;
    for text in corpus() {
        let reference = path_contains_traversal_13_0(&text);
        assert_eq!(
            path_contains_traversal(&text, Ruleset::V13_0),
            reference,
            "{text:?}"
        );
        let with_13_1 = path_contains_traversal(&text, Ruleset::V13_1);
        assert!(with_13_1 || !reference, "{text:?}");
        added_by_13_1 += usize::from(with_13_1 && !reference);
    }
    assert!(added_by_13_1 > 0);
}

#[test]
fn json_bodies_are_decided_as_13_0_did_except_for_what_value_cannot_parse() {
    let (mut unparsed, mut escaped_refused) = (0_usize, 0_usize);
    for text in corpus() {
        // A document `Value` parses: the same answer as 13.0.0.
        let document =
            serde_json::json!({ "note": text, text.as_str(): [1, { "deep": text }] }).to_string();
        let reference = json_contains_malicious_pattern_13_0(&document);
        assert_eq!(
            json_contains_malicious_pattern(&document, Ruleset::V13_0),
            reference,
            "{document}"
        );
        assert!(
            json_contains_malicious_pattern(&document, Ruleset::V13_1) || !reference,
            "{document}"
        );

        // The fragments as the body itself, which is seldom a JSON document:
        // what 13.0.0 refused is refused, and text that `Value` parses is
        // decided as 13.0.0 decided it.
        let reference = json_contains_malicious_pattern_13_0(&text);
        let now = json_contains_malicious_pattern(&text, Ruleset::V13_0);
        assert!(now || !reference, "{text:?}");
        let parsed = serde_json::from_str::<serde_json::Value>(&text).is_ok();
        assert!(now == reference || !parsed, "{text:?}");
        unparsed += usize::from(!parsed);
        assert!(
            json_contains_malicious_pattern(&text, Ruleset::V13_1) || !now,
            "{text:?}"
        );

        // The text as one string, every character escaped, beside a number
        // `Value` refuses: 13.0.0 saw no signature in such a body, and it
        // is now decided as the string that a typed handler reads from it.
        let escaped: String = text
            .encode_utf16()
            .map(|unit| format!("\\u{unit:04x}"))
            .collect();
        let body = format!(r#"{{"n":1e999,"text":"{escaped}"}}"#);
        assert!(!json_contains_malicious_pattern_13_0(&body), "{body}");
        for rules in [Ruleset::V13_0, Ruleset::V13_1] {
            assert_eq!(
                json_contains_malicious_pattern(&body, rules),
                contains_malicious_pattern(&text, rules),
                "{rules:?}: {text:?}"
            );
        }
        escaped_refused += usize::from(contains_malicious_pattern(&text, Ruleset::V13_0));
    }
    println!(
        "{unparsed} texts `Value` cannot parse; {escaped_refused} escaped strings refused that 13.0.0 passed"
    );
    assert!(unparsed > 1_000, "{unparsed}");
    assert!(escaped_refused > 1_000, "{escaped_refused}");
}
