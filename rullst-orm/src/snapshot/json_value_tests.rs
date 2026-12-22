//! The fingerprint taken from a `serde_json::Value` column equals the one
//! `fingerprint_json` takes from its copy, for every value.
//!
//! The calls borrow `JsonColumn` as the derive does: the borrow picks the
//! trait.
#![allow(clippy::needless_borrow)]

use super::{Canonical, FingerprintJsonSerialize, FingerprintJsonValue, JsonColumn};
use crate::snapshot::{UNKNOWN, fingerprint_json};
use crate::types::Json;
use serde_json::{Value, json};

/// Values with every kind of JSON node, nested, with keys that sort
/// differently from the order they were written in.
fn documents() -> Vec<Value> {
    let mut documents = vec![
        Value::Null,
        json!(true),
        json!(false),
        json!(0),
        json!(-17),
        json!(u64::MAX),
        json!(i64::MIN),
        json!(0.5),
        json!(-0.0),
        json!(1e300),
        json!(""),
        json!("text with \"quotes\", \\ and \n and é and 🦀"),
        json!([]),
        json!({}),
        json!([1, "two", null, [3, [4]], {"z": 1, "a": 2}]),
        json!({"b": 1, "a": {"y": [{"q": 1, "p": 2}], "x": true}, "": "empty key"}),
        json!({"Z": 1, "a": 2, "aa": 3, "a\u{0}": 4, "é": 5, "e": 6, "10": 7, "9": 8}),
        json!({"author": {"name": "A", "id": 3}, "tags": ["x", "y"], "score": 4.5}),
    ];
    // Deep nesting of objects in arrays in objects.
    let mut deep = json!({"leaf": [1, 2, 3]});
    for level in 0..20 {
        deep = json!({ format!("k{level}"): [deep, {"b": level, "a": -level}] });
    }
    documents.push(deep);
    documents
}

fn from_value(value: &Value) -> u64 {
    (&JsonColumn(value)).fingerprint_json()
}

#[test]
fn a_value_column_has_the_fingerprint_of_its_canonical_copy() {
    for document in documents() {
        assert_eq!(
            from_value(&document),
            fingerprint_json(&document),
            "{document}"
        );
        assert_ne!(from_value(&document), UNKNOWN, "{document}");

        let some = Some(document.clone());
        assert_eq!(
            (&JsonColumn(&some)).fingerprint_json(),
            fingerprint_json(&some)
        );
        let json = Json(document.clone());
        assert_eq!(
            (&JsonColumn(&json)).fingerprint_json(),
            fingerprint_json(&json)
        );
        let some_json = Some(Json(document.clone()));
        assert_eq!(
            (&JsonColumn(&some_json)).fingerprint_json(),
            fingerprint_json(&some_json)
        );
    }
    let none: Option<Value> = None;
    assert_eq!(
        (&JsonColumn(&none)).fingerprint_json(),
        fingerprint_json(&none)
    );
    assert_eq!(
        (&JsonColumn(&none)).fingerprint_json(),
        from_value(&Value::Null),
        "None is stored as null"
    );
    let none_json: Option<Json<Value>> = None;
    assert_eq!(
        (&JsonColumn(&none_json)).fingerprint_json(),
        fingerprint_json(&none_json)
    );
}

#[test]
fn distinct_values_keep_distinct_fingerprints() {
    let documents = documents();
    for (index, left) in documents.iter().enumerate() {
        for right in &documents[index + 1..] {
            assert_ne!(from_value(left), from_value(right), "{left} / {right}");
        }
    }
    // Key order is not data; array order is.
    let stored: Value =
        serde_json::from_str(r#"{"b":1,"a":{"y":[{"q":1,"p":2}],"x":true}}"#).expect("parse");
    let reordered = json!({ "a": { "x": true, "y": [{ "p": 2, "q": 1 }] }, "b": 1 });
    assert_eq!(from_value(&stored), from_value(&reordered));
    assert_ne!(from_value(&json!([1, 2])), from_value(&json!([2, 1])));
    assert_ne!(from_value(&json!({"a": 1})), from_value(&json!({"a": "1"})));
    assert_ne!(from_value(&json!({"a": 1})), from_value(&json!({"b": 1})));
}

#[test]
fn objects_serialize_in_key_order_whatever_order_their_map_iterates() {
    // A `Map` built by this crate's `serde_json` (no `preserve_order`) is
    // already sorted, so the entries are given in reverse here.
    let (one, two, three) = (json!(1), json!({"y": 2, "x": 1}), json!([3]));
    let keys = ["b".to_string(), "a".to_string(), "c".to_string()];
    let reversed = vec![(&keys[2], &three), (&keys[0], &two), (&keys[1], &one)];
    let mut out = Vec::new();
    super::serialize_sorted(reversed, &mut serde_json::Serializer::new(&mut out))
        .expect("serialize");
    assert_eq!(
        String::from_utf8(out).expect("utf-8"),
        r#"{"a":1,"b":{"x":1,"y":2},"c":[3]}"#
    );
    let nested = json!({"c": [{"b": 1, "a": 2}], "a": null});
    assert_eq!(
        serde_json::to_string(&Canonical(&nested)).expect("serialize"),
        r#"{"a":null,"c":[{"a":2,"b":1}]}"#
    );
}

#[test]
fn other_serialize_types_keep_the_generic_fingerprint() {
    #[derive(serde::Serialize)]
    struct Settings {
        zeta: u8,
        alpha: &'static str,
    }
    let settings = Settings {
        zeta: 1,
        alpha: "a",
    };
    assert_eq!(
        (&JsonColumn(&settings)).fingerprint_json(),
        fingerprint_json(&settings)
    );
    assert_eq!(
        (&JsonColumn(&settings)).fingerprint_json(),
        from_value(&json!({"alpha": "a", "zeta": 1}))
    );
    let list = vec![Settings {
        zeta: 2,
        alpha: "b",
    }];
    assert_eq!(
        (&JsonColumn(&list)).fingerprint_json(),
        fingerprint_json(&list)
    );
}
