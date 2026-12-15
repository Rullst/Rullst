//! Inspection of a JSON body: each key and string on its own, with its
//! escapes decoded, so JSON syntax (`"`, `:`) never joins a signature.

use super::Ruleset;
use super::text::contains_malicious_pattern;

/// Whether a key or a string of the JSON document `payload` carries a
/// signature.
///
/// Text that is not valid JSON is inspected as a whole.
pub(super) fn json_contains_malicious_pattern(payload: &str, rules: Ruleset) -> bool {
    let Ok(document) = serde_json::from_str::<serde_json::Value>(payload) else {
        return contains_malicious_pattern(payload, rules);
    };
    let mut pending = vec![&document];
    while let Some(value) = pending.pop() {
        match value {
            serde_json::Value::String(text) if contains_malicious_pattern(text, rules) => {
                return true;
            }
            serde_json::Value::Array(items) => pending.extend(items),
            serde_json::Value::Object(fields) => {
                for (key, field) in fields {
                    if contains_malicious_pattern(key, rules) {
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
