//! Masking of the value that follows a secret marker such as `password=` or
//! `bearer ` (13.1: a marker inside an ordinary word or a non-secret value no
//! longer masks it).

/// Bytes at the start of a value that decide whether it is token-shaped.
const TOKEN_PREFIX_BYTES: usize = 16;

/// Masks the value of every `marker` parameter (`password=`, `key=`, …).
///
/// A marker that starts the text or follows a character other than an ASCII
/// letter, digit, `_` or `-` (`?key=`, `&token=`, ` password=`, `>secret=`)
/// masks any value. A marker that ends a longer name (`sortkey=`,
/// `client_secret=`, `csrftoken=`) masks only a token-shaped value.
pub(super) fn redact_parameter(input: &str, marker: &str) -> String {
    redact_values_after(input, marker, true, |lower, at, value| {
        after_boundary(lower, at) || token_shaped(value)
    })
}

/// Masks a token-shaped value after `bearer `, or any value of an
/// `Authorization:` header, but not the word in `the bearer of this card`.
pub(super) fn redact_bearer(input: &str) -> String {
    redact_values_after(input, "bearer ", false, |lower, at, value| {
        token_shaped(value) || authorization_header(lower, at)
    })
}

/// One forward scan: `masks` decides from the text before the marker and the
/// first bytes of the value, before the value is measured, so an unmasked
/// value is never read to its end and a marker inside it is still examined.
fn redact_values_after(
    input: &str,
    marker: &str,
    stop_at_ampersand: bool,
    masks: impl Fn(&str, usize, &str) -> bool,
) -> String {
    // ASCII lowercasing preserves every byte offset and character boundary.
    let lower = input.to_ascii_lowercase();
    let mut output = String::with_capacity(input.len());
    let mut copied = 0usize;
    let mut offset = 0usize;
    while let Some(relative) = lower.get(offset..).and_then(|tail| tail.find(marker)) {
        let at = offset + relative;
        let start = at + marker.len();
        let Some(tail) = input.get(start..) else {
            break;
        };
        if !masks(&lower, at, tail) {
            offset = start;
            continue;
        }
        let end = tail
            .find(|character: char| {
                character.is_whitespace()
                    || matches!(character, '"' | '\'' | ',' | '<')
                    || (stop_at_ampersand && character == '&')
            })
            .map_or(input.len(), |relative_end| start + relative_end);
        if end > start {
            output.push_str(input.get(copied..start).unwrap_or_default());
            output.push_str("[REDACTED]");
            copied = end;
        }
        offset = end;
    }
    output.push_str(input.get(copied..).unwrap_or_default());
    output
}

/// Whether the marker at `at` starts the text or follows a character that
/// cannot continue a parameter name.
fn after_boundary(lower: &str, at: usize) -> bool {
    at.checked_sub(1)
        .and_then(|index| lower.as_bytes().get(index))
        .is_none_or(|byte| !(byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-')))
}

/// Whether the text before the marker at `at` ends with `authorization:`,
/// whitespace aside.
fn authorization_header(lower: &str, at: usize) -> bool {
    lower
        .get(..at)
        .is_some_and(|before| before.trim_end().ends_with("authorization:"))
}

/// Whether `value` starts with 16 bytes of the base64url, base64 and JWT
/// alphabet (letters, digits, `.`, `_`, `-`, `~`, `+`, `/`) that are not a
/// plain word: letters only, all but the first in one case.
fn token_shaped(value: &str) -> bool {
    let Some(prefix) = value.as_bytes().get(..TOKEN_PREFIX_BYTES) else {
        return false;
    };
    prefix.iter().all(|byte| {
        byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-' | b'~' | b'+' | b'/')
    }) && !plain_word(prefix)
}

fn plain_word(prefix: &[u8]) -> bool {
    let rest = prefix.get(1..).unwrap_or_default();
    prefix.iter().all(u8::is_ascii_alphabetic)
        && (rest.iter().all(u8::is_ascii_lowercase) || rest.iter().all(u8::is_ascii_uppercase))
}
