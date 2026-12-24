//! Inspection of a JSON body: each key and string on its own, with its
//! escapes decoded, so JSON syntax (`"`, `:`) never joins a signature.

use super::Ruleset;
use super::budget::Budget;
use super::fields::inspected_json_fields;
use super::text::inspect;

/// Whether a key or a string of the JSON document `payload` carries a
/// signature. The strings of the top-level `exempt` fields are not read
/// ([`inspected_json_fields`]).
///
/// Text that `serde_json::Value` cannot parse is inspected as a whole, as in
/// 13.0.0, and then string by string as well ([`any_string`]): a typed
/// handler still reads such a body when the part `Value` refuses sits in a
/// field it ignores (a number out of range, a lone surrogate escape, more
/// than 128 nested levels) or follows the first document, and the whole text
/// shows its strings only in their escaped form (`\u003Cscript`).
pub(super) fn json_contains_malicious_pattern(
    payload: &str,
    rules: Ruleset,
    exempt: &[String],
) -> bool {
    // One for all strings: each on its own could spend that of a short text.
    // Text that is no document is read twice for it.
    let budget = Budget::of(payload.len());
    if let Some(fields) = inspected_json_fields(payload, exempt) {
        return fields.iter().any(|(key, value)| {
            inspect(key, rules, &budget)
                || value
                    .as_ref()
                    .is_some_and(|value| value_carries_signature(value, rules, &budget))
        });
    }
    let Ok(document) = serde_json::from_str::<serde_json::Value>(payload) else {
        return inspect(payload, rules, &budget)
            || any_string(payload, |text| inspect(text, rules, &budget));
    };
    value_carries_signature(&document, rules, &budget)
}

/// Whether a key or a string of `document` carries a signature.
fn value_carries_signature(document: &serde_json::Value, rules: Ruleset, budget: &Budget) -> bool {
    let mut pending = vec![document];
    while let Some(value) = pending.pop() {
        match value {
            serde_json::Value::String(text) if inspect(text, rules, budget) => {
                return true;
            }
            serde_json::Value::Array(items) => pending.extend(items),
            serde_json::Value::Object(fields) => {
                for (key, field) in fields {
                    if inspect(key, rules, budget) {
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

/// Whether `refuses` returns `true` for a JSON string of `text`, decoded.
///
/// A string is what stands between two `"`, as a JSON reader delimits it: a
/// backslash escapes the byte after it. No document structure is required,
/// so the strings of text that is not one valid JSON document are found too.
/// A string without its closing quote ends with the text.
fn any_string(text: &str, mut refuses: impl FnMut(&str) -> bool) -> bool {
    let mut decoded = String::new();
    let mut rest = text;
    while let Some((_, after_quote)) = rest.split_once('"') {
        decoded.clear();
        rest = decode_string(after_quote, &mut decoded);
        if refuses(&decoded) {
            return true;
        }
    }
    false
}

/// Appends the JSON string that `text` continues to `out`, its escapes
/// decoded, and returns what follows its closing quote.
fn decode_string<'a>(text: &'a str, out: &mut String) -> &'a str {
    let mut rest = text;
    loop {
        let Some(at) = rest.find(['"', '\\']) else {
            out.push_str(rest);
            return "";
        };
        let (plain, special) = rest.split_at(at);
        out.push_str(plain);
        match special.strip_prefix('"') {
            Some(after_string) => return after_string,
            // `special` starts with the backslash.
            None => rest = decode_escape(special.get(1..).unwrap_or_default(), out),
        }
    }
}

/// Appends the character of the escape whose text after the backslash is
/// `text`, and returns what follows the escape. Anything that is not a JSON
/// escape keeps its backslash and is read on as ordinary text.
fn decode_escape<'a>(text: &'a str, out: &mut String) -> &'a str {
    if let Some((unit, after_unit)) = text.strip_prefix('u').and_then(hex_unit) {
        return decode_code_unit(unit, after_unit, out);
    }
    let mut characters = text.chars();
    let decoded = match characters.next() {
        Some('"') => '"',
        Some('\\') => '\\',
        Some('/') => '/',
        Some('b') => '\u{8}',
        Some('f') => '\u{c}',
        Some('n') => '\n',
        Some('r') => '\r',
        Some('t') => '\t',
        _ => {
            out.push('\\');
            return text;
        }
    };
    out.push(decoded);
    characters.as_str()
}

/// Appends the character of the UTF-16 code unit `unit` that a `\uXXXX`
/// escape named, joined with the low surrogate escape that follows a high
/// one, and returns what follows. A surrogate without its pair becomes
/// U+FFFD, as a reader that accepts it would make of it at most.
fn decode_code_unit<'a>(unit: u32, after_unit: &'a str, out: &mut String) -> &'a str {
    if (0xD800..=0xDBFF).contains(&unit)
        && let Some((low, after_pair)) = after_unit.strip_prefix("\\u").and_then(hex_unit)
        && (0xDC00..=0xDFFF).contains(&low)
    {
        let code_point = 0x10000 + ((unit - 0xD800) << 10) + (low - 0xDC00);
        out.push(char::from_u32(code_point).unwrap_or(char::REPLACEMENT_CHARACTER));
        return after_pair;
    }
    out.push(char::from_u32(unit).unwrap_or(char::REPLACEMENT_CHARACTER));
    after_unit
}

/// The value of the four hexadecimal digits that start `text`, and the rest.
fn hex_unit(text: &str) -> Option<(u32, &str)> {
    let digits = text.get(..4)?;
    if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    Some((u32::from_str_radix(digits, 16).ok()?, text.get(4..)?))
}

#[cfg(test)]
#[path = "json_tests.rs"]
mod tests;
