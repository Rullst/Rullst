//! A byte-level check that rules out PII masking before any character is
//! decoded.
//!
//! Both patterns are anchored on ASCII: a card is a run of ASCII digits, an
//! address needs an `@`. Every non-ASCII character is encoded with bytes
//! from `0x80` up, which this check treats as possible address characters
//! (they may be letters), so it never misses a value [`super::mask_pii`]
//! would mask. It may report a text that masking leaves unchanged; the
//! caller then runs the masker.

/// The fewest digits in a run masked as a payment card. Such a run spans at
/// least this many consecutive digits, spaces and hyphens.
const MIN_CARD_DIGITS: usize = 13;

/// Whether masking could change `text`. `false` is exact: the masker returns
/// the input unchanged. With `json`, a `\u` escape also counts, because it
/// can decode to a digit or an `@` inside a string literal.
pub(super) fn may_need_masking(text: &str, json: bool) -> bool {
    has_card_run(text.as_bytes())
        || has_address_candidate(text)
        || (json && has_unicode_escape(text))
}

/// A digit, space or hyphen: a byte a card run may contain.
fn is_run_byte(byte: u8) -> bool {
    byte.is_ascii_digit() || byte == b' ' || byte == b'-'
}

/// Whether a run of at least 13 ASCII digits occurs.
///
/// A run lies inside a stretch of run bytes at least 13 long, and every such
/// stretch holds a probed position: probes are 13 bytes apart after each
/// other byte. Only a stretch around a probe is read in full, so text with
/// few digits and spaces is skipped 13 bytes at a time.
fn has_card_run(bytes: &[u8]) -> bool {
    let mut probe = MIN_CARD_DIGITS - 1;
    while let Some(&byte) = bytes.get(probe) {
        if !is_run_byte(byte) {
            probe += MIN_CARD_DIGITS;
            continue;
        }
        let before = bytes.get(..probe).unwrap_or_default();
        // The other byte before the stretch may stay in the slice: before the
        // first digit it changes nothing.
        let start = before
            .iter()
            .rposition(|byte| !is_run_byte(*byte))
            .unwrap_or(0);
        let after = bytes.get(probe..).unwrap_or_default();
        let end = after
            .iter()
            .position(|byte| !is_run_byte(*byte))
            .map_or(bytes.len(), |other| probe + other);
        if stretch_has_card_run(bytes.get(start..end).unwrap_or_default()) {
            return true;
        }
        probe = end + MIN_CARD_DIGITS;
    }
    false
}

/// Whether a stretch of digits, spaces and hyphens, after at most one other
/// byte, holds a card run, with
/// the run rules of `measure_digit_run`: digits separated by at most two
/// consecutive separators; a third separator ends the run.
fn stretch_has_card_run(stretch: &[u8]) -> bool {
    let mut digits = 0;
    let mut separators = 0;
    for &byte in stretch {
        if byte.is_ascii_digit() {
            digits += 1;
            separators = 0;
            if digits >= MIN_CARD_DIGITS {
                return true;
            }
        } else if separators < 2 {
            separators += 1;
        } else {
            digits = 0;
            separators = 0;
        }
    }
    false
}

/// A byte of the local part: an ASCII letter, digit or `._%+-`, or any byte
/// of a non-ASCII character.
fn is_local_byte(byte: u8) -> bool {
    !byte.is_ascii()
        || byte.is_ascii_alphanumeric()
        || matches!(byte, b'.' | b'_' | b'%' | b'+' | b'-')
}

/// A byte of the domain: an ASCII letter, digit, `-` or `.`, or any byte of a
/// non-ASCII character.
fn is_domain_byte(byte: u8) -> bool {
    !byte.is_ascii() || byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.')
}

/// Whether some `@` could start an address the e-mail pass masks: at least
/// two local-part bytes before it and, after it, either a non-ASCII byte in
/// the domain or an ASCII domain of more than three bytes that
/// [`has_email_domain`] accepts (which needs a dot).
fn has_address_candidate(text: &str) -> bool {
    let bytes = text.as_bytes();
    text.match_indices('@').any(|(at, _)| {
        let before = bytes.get(..at).unwrap_or_default();
        if before
            .iter()
            .rev()
            .take(2)
            .filter(|byte| is_local_byte(**byte))
            .count()
            < 2
        {
            return false;
        }
        let after = bytes.get(at + 1..).unwrap_or_default();
        let domain_len = after
            .iter()
            .take_while(|byte| is_domain_byte(**byte))
            .count();
        let domain = after.get(..domain_len).unwrap_or_default();
        if !domain.is_ascii() {
            return true;
        }
        domain_len > 3 && {
            let chars: Vec<char> = domain.iter().map(|byte| char::from(*byte)).collect();
            has_email_domain(&chars)
        }
    })
}

/// Static-asset extensions that follow `@` in versioned or density-suffixed
/// file names (`logo@2x.png`) but are not top-level domains.
const ASSET_EXTENSIONS: [&str; 23] = [
    "avif", "bmp", "cjs", "css", "eot", "gif", "htm", "html", "ico", "jpeg", "jpg", "js", "json",
    "map", "mjs", "otf", "png", "svg", "ttf", "wasm", "webp", "woff", "woff2",
];

/// Whether the text after `@` ends in an e-mail top-level domain: at least two
/// letters (or a `xn--` IDN label) that are not a static-asset extension.
/// Package versions (`htmx.org@2.0.4`) and asset names (`logo@2x.png`)
/// therefore do not look like addresses.
pub(super) fn has_email_domain(domain: &[char]) -> bool {
    let trimmed_len = domain.len() - domain.iter().rev().take_while(|c| **c == '.').count();
    let domain = &domain[..trimmed_len];
    let Some(dot) = domain.iter().rposition(|c| *c == '.') else {
        return false;
    };
    let tld: String = domain[dot + 1..]
        .iter()
        .map(char::to_ascii_lowercase)
        .collect();
    let alphabetic = tld.chars().count() >= 2 && tld.chars().all(char::is_alphabetic);
    (alphabetic || tld.starts_with("xn--")) && !ASSET_EXTENSIONS.contains(&tld.as_str())
}

/// Whether `text`, what follows the last dot of a file name, starts with a
/// static-asset extension.
pub(super) fn is_asset_extension(text: &[char]) -> bool {
    let extension: String = text
        .iter()
        .take_while(|c| c.is_ascii_alphanumeric())
        .collect();
    ASSET_EXTENSIONS.contains(&extension.as_str())
}

/// Whether the text holds `\u`, the start of a JSON Unicode escape.
fn has_unicode_escape(text: &str) -> bool {
    text.match_indices('\\')
        .any(|(at, _)| text.as_bytes().get(at + 1) == Some(&b'u'))
}

#[cfg(test)]
#[path = "pii_scan_tests.rs"]
mod tests;
