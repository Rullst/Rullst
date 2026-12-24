//! Signature inspection of one text value (a query, a header value, a cookie
//! pair, a body or one of its strings) and of the request path: percent
//! decoding, lowercasing, then the traversal signatures and the structural
//! detector.

use super::budget::Budget;
use super::{Ruleset, detect};

/// Path-traversal signatures, checked in the query, headers, bodies and the
/// percent-decoded request path.
pub(super) static PATH_TRAVERSAL_PATTERNS: &[&str] = &["../", "..\\", "/etc/passwd", "win.ini"];

/// Helper to decode a hex char pair to a single byte.
#[cfg_attr(mutants, mutants::skip)]
fn hex_decode_char(c1: u8, c2: u8) -> Option<u8> {
    let b1 = (c1 as char).to_digit(16)?;
    let b2 = (c2 as char).to_digit(16)?;
    Some(((b1 << 4) | b2) as u8)
}

/// WebAssembly-compatible URL decoding helper.
#[cfg_attr(mutants, mutants::skip)]
pub(super) fn url_decode(s: &str) -> String {
    let mut decoded_bytes = Vec::with_capacity(s.len());
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'+' {
            decoded_bytes.push(b' ');
            i += 1;
            continue;
        }
        if b == b'%' && i + 2 < bytes.len() {
            let h1 = bytes[i + 1];
            let h2 = bytes[i + 2];
            if let Some(d) = hex_decode_char(h1, h2) {
                decoded_bytes.push(d);
                i += 3;
                continue;
            }
        }
        decoded_bytes.push(b);
        i += 1;
    }
    String::from_utf8_lossy(&decoded_bytes).into_owned()
}

/// Stack-buffer size for lowercasing short plain-ASCII WAF inputs without a
/// heap allocation.
const STACK_LOWERCASE_LIMIT: usize = 256;

fn check_lowered_payload(payload_lower: &str, rules: Ruleset, budget: &Budget) -> bool {
    PATH_TRAVERSAL_PATTERNS
        .iter()
        .any(|pattern| payload_lower.contains(pattern))
        || detect::is_injection(payload_lower, rules, budget)
}

/// Fast path for plain-ASCII values without `%` or `+`: avoids allocating a
/// URL-decoded buffer and stack-lowercases inputs up to
/// [`STACK_LOWERCASE_LIMIT`] bytes. Only chooses an equivalent path to
/// [`contains_malicious_pattern`].
#[cfg_attr(mutants, mutants::skip)]
fn contains_malicious_pattern_ascii_fast(
    payload: &str,
    rules: Ruleset,
    budget: &Budget,
) -> Option<bool> {
    if !is_plain_ascii(payload) {
        return None;
    }
    if !payload.bytes().any(|byte| byte.is_ascii_uppercase()) {
        return Some(check_lowered_payload(payload, rules, budget));
    }
    if payload.len() <= STACK_LOWERCASE_LIMIT {
        let mut buf = [0_u8; STACK_LOWERCASE_LIMIT];
        let slice = &mut buf[..payload.len()];
        slice.copy_from_slice(payload.as_bytes());
        slice.make_ascii_lowercase();
        if let Ok(lower) = std::str::from_utf8(slice) {
            return Some(check_lowered_payload(lower, rules, budget));
        }
    }
    let lower = payload.to_ascii_lowercase();
    Some(check_lowered_payload(&lower, rules, budget))
}

/// Whether `payload` carries a traversal or injection signature of `rules`
/// after one percent-decoding pass, as in 13.0.0; under [`Ruleset::V13_1`]
/// also after a second one.
pub(super) fn contains_malicious_pattern(payload: &str, rules: Ruleset) -> bool {
    inspect(payload, rules, &Budget::of(payload.len()))
}

/// [`contains_malicious_pattern`] with the `budget` for all decodings.
pub(super) fn inspect(payload: &str, rules: Ruleset, budget: &Budget) -> bool {
    if let Some(matched) = contains_malicious_pattern_ascii_fast(payload, rules, budget) {
        return matched;
    }
    let first_decoded = url_decode(payload);
    if check_lowered_payload(&first_decoded.to_lowercase(), rules, budget) {
        return true;
    }
    // One bounded second percent-decoding pass catches double-encoded probes
    // such as `%253cscript` without looping indefinitely. A `%` that stands
    // for itself decodes nothing: the same text need not be read again.
    rules.adds_13_1()
        && first_decoded.contains('%')
        && (has_escape(&first_decoded) || first_decoded.contains('+'))
        && check_lowered_payload(&url_decode(&first_decoded).to_lowercase(), rules, budget)
}

/// Whether `text` holds an escape that [`url_decode`] decodes.
fn has_escape(text: &str) -> bool {
    text.as_bytes()
        .windows(3)
        .any(|bytes| bytes[0] == b'%' && hex_decode_char(bytes[1], bytes[2]).is_some())
}

/// Whether the percent-decoded request path carries a traversal signature.
///
/// Routers decode path parameters, so `/files/..%2f..%2fetc%2fpasswd` reaches
/// a `{name}` handler as `../../etc/passwd`. Only the traversal group applies
/// to the path: SQL and command words are ordinary in slugs and file names.
/// Under [`Ruleset::V13_1`] the path is decoded a second time as well.
pub(super) fn path_contains_traversal(path: &str, rules: Ruleset) -> bool {
    if is_plain_ascii(path) {
        // Nothing to decode, and ASCII lowercases byte by byte.
        return PATH_TRAVERSAL_PATTERNS
            .iter()
            .any(|pattern| contains_ignore_ascii_case(path, pattern));
    }
    let first_decoded = url_decode(path);
    let first_lower = first_decoded.to_lowercase();
    if PATH_TRAVERSAL_PATTERNS
        .iter()
        .any(|pattern| first_lower.contains(pattern))
    {
        return true;
    }
    if rules.adds_13_1() && first_decoded.contains('%') {
        let second_lower = url_decode(&first_decoded).to_lowercase();
        return PATH_TRAVERSAL_PATTERNS
            .iter()
            .any(|pattern| second_lower.contains(pattern));
    }
    false
}

/// Whether `text` is ASCII without `%` or `+`, so [`url_decode`] returns it
/// unchanged and lowercasing changes only ASCII letters. It only chooses
/// between two ways of computing the same answer.
#[cfg_attr(mutants, mutants::skip)]
fn is_plain_ascii(text: &str) -> bool {
    text.bytes()
        .all(|byte| byte.is_ascii() && byte != b'%' && byte != b'+')
}

/// Whether `haystack` contains `needle` when ASCII letters are compared
/// without case. An empty `needle` is contained, as in [`str::contains`].
pub(super) fn contains_ignore_ascii_case(haystack: &str, needle: &str) -> bool {
    needle.is_empty()
        || haystack
            .as_bytes()
            .windows(needle.len())
            .any(|window| window.eq_ignore_ascii_case(needle.as_bytes()))
}
