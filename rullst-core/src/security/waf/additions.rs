//! Signatures that only [`Ruleset::V13_1`](super::Ruleset::V13_1) applies:
//! forms of the 13.0.0 signatures that 13.0.0 never matched. Each one
//! refuses text that 13.0.0 accepted, which is why `[app] behavior`
//! selects them.
//!
//! The texts these functions read are lowercased, and every run of
//! whitespace is one space, except where a function says otherwise.

use super::Ruleset;
use super::context::{SCRIPT_SCHEME, has_script_scheme, sentence_context};
use super::detect::{skip_spaces, word_at};

/// Inline HTML event handler attributes matched at a word start with
/// optional spaces before `=`.
pub(super) const EVENT_HANDLERS: &[&str] = &["onload", "onerror", "onfocus", "onmouseover"];

/// `<svg>`, `<svg ...>`, `<svg/...>`, but not another name such as `<svgicon>`.
pub(super) fn svg_tag(text: &[u8]) -> bool {
    text.strip_prefix(b"<svg")
        .is_some_and(|rest| rest.first().is_none_or(|b| matches!(b, b' ' | b'/' | b'>')))
}

/// `onload =`, `onerror =`, `onfocus=`, `onmouseover =` at a word start.
pub(super) fn event_handler_attr(text: &[u8]) -> bool {
    EVENT_HANDLERS.iter().any(|handler| {
        word_at(text, 0, handler).is_some_and(|end| text.get(skip_spaces(text, end)) == Some(&b'='))
    })
}

/// The bytes a browser removes from a URL wherever they stand (tab, line
/// feed, carriage return), and the character references that spell them in
/// markup, which an attribute value decodes before the URL is read.
const URL_IGNORED_REFERENCES: &[&[u8]] = &[b"&tab;", b"&newline;"];

/// The length of the tab, line feed or carriage return at the start of
/// `text`, written as the byte or as a character reference (`&#9;`,
/// `&#x0a`, `&tab;`, `&newline;`; a numeric one with any number of leading
/// zeros and an optional `;`), or `None`.
fn url_ignored_at(text: &[u8]) -> Option<usize> {
    match text.first()? {
        b'\t' | b'\n' | b'\r' => return Some(1),
        b'&' => {}
        _ => return None,
    }
    if let Some(reference) = URL_IGNORED_REFERENCES
        .iter()
        .find(|reference| text.starts_with(reference))
    {
        return Some(reference.len());
    }
    let after_prefix = text.strip_prefix(b"&#")?;
    let (radix, digits) = match after_prefix.strip_prefix(b"x") {
        Some(hexadecimal) => (16, hexadecimal),
        None => (10, after_prefix),
    };
    let zeros = digits.iter().take_while(|byte| **byte == b'0').count();
    let significant = &digits[zeros..];
    let length = significant
        .iter()
        .take(3)
        .take_while(|byte| char::from(**byte).is_digit(radix))
        .count();
    let value = std::str::from_utf8(&significant[..length])
        .ok()
        .and_then(|digits| u32::from_str_radix(digits, radix).ok())?;
    if !matches!(value, 9 | 10 | 13) {
        return None;
    }
    let end = text.len() - significant.len() + length;
    Some(end + usize::from(text.get(end) == Some(&b';')))
}

/// Whether `text`, read before whitespace is collapsed, holds `javascript:`
/// where it can be a URL scheme; under the 13.1 rules also one split by
/// characters a URL ignores ([`broken_script_scheme`]).
pub(super) fn script_scheme(text: &[u8], rules: Ruleset) -> bool {
    has_script_scheme(text) || (rules.adds_13_1() && broken_script_scheme(text))
}

/// Whether `text`, read before whitespace is collapsed, holds `javascript:`
/// with a tab, line feed or carriage return (or a character reference to
/// one) between two of its characters, or with its colon as a named
/// reference, where it can be a URL scheme: a
/// browser removes those from a URL, so `java<TAB>script:` runs as
/// `javascript:`. The scheme is judged in place as
/// [`has_script_scheme`] judges an intact
/// one, from the bytes before it and the byte after it, so a text with many
/// such schemes costs one pass, not one per scheme.
pub(super) fn broken_script_scheme(text: &[u8]) -> bool {
    (0..text.len()).any(|at| {
        text[at] == b'j'
            && broken_scheme_end(text, at)
                .is_some_and(|end| !sentence_context(&text[..at], text.get(end).copied()))
    })
}

/// Whether the collapsed text holds at `at` a `javascript:` that
/// [`broken_script_scheme`] may find in the text before collapsing: spaces
/// (which tabs and line breaks became) or character references between its
/// characters. A cheap test in the detector's one scan, so that the exact
/// one runs only on a text that has such a candidate.
pub(super) fn split_scheme_at(text: &[u8], at: usize) -> bool {
    scheme_end(text, at, |rest| {
        if rest.first() == Some(&b' ') {
            Some(1)
        } else {
            url_ignored_at(rest)
        }
    })
    .is_some()
}

/// The named reference that spells the colon of a scheme in markup.
const COLON_REFERENCE: &[u8] = b"&colon;";

/// The offset after `javascript:` spelled from `at` with at least one
/// character a URL ignores between its characters, or with its colon as
/// [`COLON_REFERENCE`].
fn broken_scheme_end(text: &[u8], at: usize) -> Option<usize> {
    scheme_end(text, at, url_ignored_at)
}

/// The offset after `javascript:` spelled from `at` with at least one run
/// that `skipped` measures between its characters, or with its colon as
/// [`COLON_REFERENCE`].
fn scheme_end(text: &[u8], at: usize, skipped: impl Fn(&[u8]) -> Option<usize>) -> Option<usize> {
    let mut position = at;
    let mut ignored = false;
    for (index, expected) in SCRIPT_SCHEME.iter().enumerate() {
        if index > 0 {
            while let Some(length) = text.get(position..).and_then(&skipped) {
                position += length;
                ignored = true;
            }
        }
        if text.get(position) == Some(expected) {
            position += 1;
        } else if *expected == b':'
            && text
                .get(position..)
                .is_some_and(|rest| rest.starts_with(COLON_REFERENCE))
        {
            position += COLON_REFERENCE.len();
            ignored = true;
        } else {
            return None;
        }
    }
    ignored.then_some(position)
}

#[cfg(test)]
#[path = "additions_tests.rs"]
mod tests;
