//! What an exempt field takes out of a form, a JSON object and a multipart
//! form, and every shape in which nothing is taken out.

#![allow(clippy::unwrap_used)]

use super::super::{Ruleset, json::json_contains_malicious_pattern};
use super::*;
use serde_json::json;
use std::sync::{Arc, Mutex};

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|name| (*name).to_owned()).collect()
}

/// What the body signatures read of the form `body` when `bio` and `note`
/// are exempt.
fn inspected(body: &str) -> String {
    form_without_exempt_values(body, &names(&["bio", "note"])).into_owned()
}

#[test]
fn a_field_counts_only_when_the_body_names_it_once() {
    let exempt = names(&["b", "a", "c"]);
    let once = |keys: &[&str]| sent_once(&exempt, keys.iter());
    assert_eq!(once(&["a", "b", "b", "x"]), ["a"]);
    assert_eq!(once(&["a", "b", "c"]), ["b", "a", "c"]);
    assert_eq!(once(&["c", "x", "c", "c"]), [""; 0]);
    assert_eq!(once(&[]), [""; 0]);
    assert_eq!(once(&["A", "ab", " a", ""]), [""; 0]);
    assert_eq!(sent_once(&[], ["a"].iter()), [""; 0]);
}

#[test]
fn only_the_bytes_a_form_serializer_writes_make_an_encoded_form() {
    for byte in 0..=u8::MAX {
        let expected = byte.is_ascii_alphanumeric() || b"-_.!~*'()+%&=".contains(&byte);
        let Ok(text) = std::str::from_utf8(&[byte]).map(str::to_owned) else {
            continue;
        };
        assert_eq!(is_encoded_form(&text), expected, "{byte:#x}");
        assert_eq!(is_encoded_form(&format!("a=b{text}c")), expected);
    }
    assert!(is_encoded_form(""));
    assert!(is_encoded_form("a=1&b=two+words&c=%3Cx%3E&d=it's!~*(ok)"));
    assert!(!is_encoded_form("a=caf\u{e9}"));
}

#[test]
fn the_value_of_an_exempt_form_field_is_not_read() {
    for (body, expected) in [
        ("bio=hello&name=Ana", "bio=&name=Ana"),
        (
            "name=Ana&bio=cd+..%2F..%2Fsrc+%26%26+ls&age=3",
            "name=Ana&bio=&age=3",
        ),
        ("a=1&bio=x&note=y", "a=1&bio=&note="),
        ("bio=%3Cscript%3E", "bio="),
        ("bio=a=b&x=1", "bio=&x=1"),
        ("bio=it's+(fine)!~*&x=100%", "bio=&x=100%"),
        ("=x&bio=y", "=x&bio="),
        ("&&bio=x&&", "&&bio=&&"),
        // Nothing to take out.
        ("name=Ana&age=3", "name=Ana&age=3"),
        ("bio=", "bio="),
        ("bio&x=1", "bio&x=1"),
        ("", ""),
        // Other names, however close.
        ("bio2=x&mybio=y&bi=z&bio=w", "bio2=x&mybio=y&bi=z&bio="),
        ("Bio=x&BIO=y&bio=z", "Bio=x&BIO=y&bio="),
        ("b+io=x&bio+=y", "b+io=x&bio+=y"),
        ("b%69o=x", "b%69o=x"),
        ("%62%69%6F=x", "%62%69%6F=x"),
        ("bio%3D=x", "bio%3D=x"),
        // A name sent twice, in any spelling that decodes to it.
        ("bio=x&bio=y", "bio=x&bio=y"),
        ("bio=x&a=1&bio=y&note=z", "bio=x&a=1&bio=y&note="),
        ("bio=x&b%69o=y", "bio=x&b%69o=y"),
        ("%62io=x&bio=y", "%62io=x&bio=y"),
        ("bio=x&b%69%6F=y", "bio=x&b%69%6F=y"),
        ("bio&bio=y", "bio&bio=y"),
        // An escape that does not decode to the name leaves it sent once.
        ("bio=x&b%2569o=y", "bio=&b%2569o=y"),
        ("bio=x&bio%20=y", "bio=&bio%20=y"),
    ] {
        assert_eq!(inspected(body), expected, "{body}");
    }
    assert_eq!(form_without_exempt_values("bio=x", &[]), "bio=x");
}

#[test]
fn a_body_that_is_not_an_encoded_form_is_read_whole() {
    for body in [
        "bio=a;role=b",
        "bio=x;bio=y",
        "bio=hello world",
        "bio=x\n",
        "bio=x\r\nrole=y",
        "bio=caf\u{e9}",
        "bio=a/b",
        "bio=a:b",
        "bio=a,b",
        "bio=a@b",
        "bio=a$b",
        "bio=a?b",
        "bio=a#b",
        "bio=[x]",
        "bio=<b>",
        "bio=\"x\"",
        "bio=x\u{0}",
        r#"{"a":"&bio=","role":"<script>"}"#,
        r#"{"bio":"x"}"#,
        "<form><bio>&bio=x</bio></form>",
    ] {
        let read = form_without_exempt_values(body, &names(&["bio"]));
        assert!(matches!(read, Cow::Borrowed(_)), "{body}");
        assert_eq!(read, body);
    }
}

fn json_fields(payload: &str) -> Option<Vec<(String, Option<serde_json::Value>)>> {
    inspected_json_fields(payload, &names(&["bio", "note"]))
}

fn field(key: &str, value: serde_json::Value) -> (String, Option<serde_json::Value>) {
    (key.to_owned(), Some(value))
}

fn skipped(key: &str) -> (String, Option<serde_json::Value>) {
    (key.to_owned(), None)
}

#[test]
fn the_string_of_an_exempt_top_level_json_key_is_not_read() {
    for (payload, expected) in [
        (
            r#"{"bio":"<script>","name":"Ana","note":"x"}"#,
            vec![skipped("bio"), field("name", json!("Ana")), skipped("note")],
        ),
        (r#"{"bio":""}"#, vec![skipped("bio")]),
        (r#" { "name" : 1 } "#, vec![field("name", json!(1))]),
        ("{}", vec![]),
        // An escaped key is the key every JSON reader sees.
        (r#"{"b\u0069o":"x"}"#, vec![skipped("bio")]),
        // Only a string is a text field.
        (
            r#"{"bio":{"text":"x"},"note":["x"]}"#,
            vec![
                field("bio", json!({"text": "x"})),
                field("note", json!(["x"])),
            ],
        ),
        (
            r#"{"bio":5,"note":null}"#,
            vec![field("bio", json!(5)), field("note", json!(null))],
        ),
        // Only a top-level key is a field.
        (
            r#"{"profile":{"bio":"x"},"list":[{"bio":"y"}]}"#,
            vec![
                field("profile", json!({"bio": "x"})),
                field("list", json!([{"bio": "y"}])),
            ],
        ),
        // Other names.
        (
            r#"{"Bio":"x","bio ":"y","bio":"z"}"#,
            vec![
                field("Bio", json!("x")),
                field("bio ", json!("y")),
                skipped("bio"),
            ],
        ),
        // A key written twice: every value is read, in document order.
        (
            r#"{"bio":"a","x":1,"bio":"b","note":"n"}"#,
            vec![
                field("bio", json!("a")),
                field("x", json!(1)),
                field("bio", json!("b")),
                skipped("note"),
            ],
        ),
        (
            r#"{"b\u0069o":"a","bio":"b"}"#,
            vec![field("bio", json!("a")), field("bio", json!("b"))],
        ),
        (
            r#"{"x":1,"x":2}"#,
            vec![field("x", json!(1)), field("x", json!(2))],
        ),
    ] {
        assert_eq!(json_fields(payload), Some(expected), "{payload}");
    }
}

#[test]
fn a_body_that_is_not_one_json_object_has_no_exempt_field() {
    for payload in [
        r#"[{"bio":"x"}]"#,
        r#""bio""#,
        "1",
        "null",
        "",
        " ",
        r#"{"bio":"x""#,
        r#"{"bio":"x",}"#,
        r#"{"bio":"x"} {"a":1}"#,
        r#"{"bio":"x"}x"#,
        r#"{"n":1e999,"bio":"x"}"#,
        r#"{"bio":"\ud800"}"#,
        r#"{bio:"x"}"#,
        r#"{'bio':'x'}"#,
        r#"{"bio":"x"/* c */}"#,
        "bio=x",
    ] {
        assert_eq!(json_fields(payload), None, "{payload}");
    }
    // More nested levels than `serde_json` reads.
    let deep = format!(
        r#"{{"bio":"x","d":{}1{}}}"#,
        "[".repeat(200),
        "]".repeat(200)
    );
    assert_eq!(json_fields(&deep), None);
    // Without an exempt field the body is not read here at all.
    assert_eq!(inspected_json_fields(r#"{"bio":"x"}"#, &[]), None);
    let not_an_object = serde_json::from_str::<Entries>("[1]").err().unwrap();
    assert!(
        not_an_object
            .to_string()
            .starts_with("invalid type: sequence, expected a JSON object"),
        "{not_an_object}"
    );
}

#[test]
fn json_signatures_outside_an_exempt_string_are_refused() {
    let exempt = names(&["bio"]);
    let script = "<script>alert(1)</script>";
    for rules in [Ruleset::V13_0, Ruleset::V13_1] {
        let refused = |payload: &str| json_contains_malicious_pattern(payload, rules, &exempt);
        for (payload, expected) in [
            (json!({"bio": script, "name": "Ana"}).to_string(), false),
            (
                json!({"bio": "cd ../../src && ls", "n": 1}).to_string(),
                false,
            ),
            (json!({"bio": "fine", "name": script}).to_string(), true),
            (json!({"bio": script, "name": script}).to_string(), true),
            (json!({"bio": "x", script: "y"}).to_string(), true),
            (json!({"bio": {"text": script}}).to_string(), true),
            (json!({"bio": [script]}).to_string(), true),
            (json!({"profile": {"bio": script}}).to_string(), true),
            (json!({"Bio": script}).to_string(), true),
            (json!([{"bio": script}]).to_string(), true),
            (format!(r#"{{"bio":"{script}","bio":"fine"}}"#), true),
            (format!(r#"{{"bio":"fine","bio":"{script}"}}"#), true),
            (format!(r#"{{"b\u0069o":"fine","bio":"{script}"}}"#), true),
            (format!(r#"{{"bio":"x"}} {{"role":"{script}"}}"#), true),
            (format!(r#"{{"n":1e999,"bio":"{script}"}}"#), true),
            (format!(r#"{{"bio":"{script}""#), true),
            ("bio=%3Cscript%3E".to_owned(), true),
        ] {
            assert_eq!(refused(&payload), expected, "{rules:?}: {payload}");
        }
        // The same bodies without the setting, where no field is exempt.
        assert!(json_contains_malicious_pattern(
            &json!({"bio": script}).to_string(),
            rules,
            &[]
        ));
    }
    // A listed name is read as a key like any other.
    let odd = names(&[script]);
    let payload = json!({ script: "fine" }).to_string();
    assert!(json_contains_malicious_pattern(
        &payload,
        Ruleset::V13_0,
        &odd
    ));
}

/// The lines the WAF logs while `run` runs.
fn logged<T>(run: impl FnOnce() -> T) -> (T, String) {
    #[derive(Clone, Default)]
    struct Capture(Arc<Mutex<Vec<u8>>>);
    impl std::io::Write for Capture {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let capture = Capture::default();
    let writer = capture.clone();
    let subscriber = tracing_subscriber::fmt()
        .without_time()
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    let result = tracing::subscriber::with_default(subscriber, run);
    let logs = String::from_utf8_lossy(&capture.0.lock().unwrap()).into_owned();
    (result, logs)
}

fn earlier(fields: &[(&str, &str)]) -> Vec<(String, String)> {
    fields
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect()
}

#[test]
fn the_value_of_an_exempt_multipart_field_is_not_read() {
    let exempt = MultipartExemptFields::of(&names(&["bio", "x<script>"]));
    let script = "<script>alert(1)</script>";
    for rules in [Ruleset::V13_0, Ruleset::V13_1] {
        let enforce = MultipartFieldInspection::Enforce(rules);
        for (read, name, value, expected) in [
            (earlier(&[]), "bio", script, false),
            (earlier(&[("name", script)]), "bio", script, false),
            (earlier(&[]), "bio", "", false),
            // Every other field, however close its name.
            (earlier(&[]), "comment", script, true),
            (earlier(&[]), "Bio", script, true),
            (earlier(&[]), "bio ", script, true),
            (earlier(&[]), "bi", script, true),
            (earlier(&[]), "comment", "fine", false),
            // The name of an exempt field is still read.
            (earlier(&[]), "x<script>", "fine", true),
            // A name sent twice: both values are read.
            (earlier(&[("bio", "fine")]), "bio", script, true),
            (earlier(&[("bio", script)]), "bio", "fine", true),
            (earlier(&[("a", "1"), ("bio", script)]), "bio", "fine", true),
            (earlier(&[("bio", "fine")]), "bio", "fine", false),
            (
                earlier(&[("bio", "fine"), ("bio", script)]),
                "bio",
                "x",
                false,
            ),
        ] {
            assert_eq!(
                enforce.refuses_field("/profile", &exempt, &read, name, value),
                expected,
                "{rules:?}: {read:?} {name:?} {value:?}"
            );
        }
        // Without exempt fields, as `refuses`.
        let none = MultipartExemptFields::default();
        assert!(enforce.refuses_field("/profile", &none, &[], "bio", script));
        assert!(!enforce.refuses_field("/profile", &none, &[], "bio", "fine"));
    }
    // The rules added in 13.1.0 follow the same fields.
    let added = MultipartFieldInspection::Enforce(Ruleset::V13_1);
    assert!(!added.refuses_field("/profile", &exempt, &[], "bio", "<svg>"));
    assert!(added.refuses_field("/profile", &exempt, &[], "icon", "<svg>"));
}

#[test]
fn development_reports_the_same_multipart_fields_without_refusing() {
    let exempt = MultipartExemptFields::of(&names(&["bio"]));
    let report = MultipartFieldInspection::Report(Ruleset::V13_0);
    let script = "<script>alert(1)</script>";
    let (refused, logs) = logged(|| {
        [
            report.refuses_field("/profile", &exempt, &[], "bio", script),
            report.refuses_field("/profile", &exempt, &[], "name", "fine"),
        ]
    });
    assert_eq!((refused, logs.as_str()), ([false, false], ""));

    let (refused, logs) = logged(|| report.refuses_field("/profile", &exempt, &[], "name", script));
    assert!(!refused);
    assert_eq!(logs.lines().count(), 1, "{logs}");
    assert!(
        logs.contains("rule=\"multipart-field-signature\""),
        "{logs}"
    );
    assert!(logs.contains("path=\"/profile\""), "{logs}");
    assert!(!logs.contains("script") && !logs.contains("bio"), "{logs}");

    // A name sent twice is reported for each value that carries a signature.
    let twice = earlier(&[("bio", script)]);
    let (refused, logs) =
        logged(|| report.refuses_field("/profile", &exempt, &twice, "bio", script));
    assert!(!refused);
    assert_eq!(logs.lines().count(), 2, "{logs}");
    let (_, logs) = logged(|| report.refuses_field("/profile", &exempt, &twice, "bio", "fine"));
    assert_eq!(logs.lines().count(), 1, "{logs}");
}
