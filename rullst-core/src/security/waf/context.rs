//! The context two signatures of 13.0.0 need before they refuse a text.
//!
//! 13.0.0 matched `javascript:` and `sleep(` wherever they stood, so it
//! refused a sentence such as "In JavaScript: use let" and Rust source such
//! as `thread::sleep(Duration::from_millis(10))`. Since 13.1.0, under every
//! [`Ruleset`](super::Ruleset), each of them has one form that is not a
//! signature. Every other occurrence refuses the text as before.

/// The script URL scheme, lowercased as the inspected text is.
pub(super) const SCRIPT_SCHEME: &[u8; 11] = b"javascript:";

/// Whether `text` holds `javascript:` at `at`.
pub(super) fn script_scheme_at(text: &[u8], at: usize) -> bool {
    text.get(at..)
        .is_some_and(|rest| rest.starts_with(SCRIPT_SCHEME))
}

/// Whether `javascript:` stands in `text` where it can be a URL scheme.
///
/// A browser reads the scheme at the start of a URL, and markup places a URL
/// after a delimiter: the start of a value, a quote, `=`, `(`, `<`, `>`, a
/// line break. Only one position is none of them, and there the text passes:
/// inside a sentence, after a letter and one or more spaces, when whitespace
/// or the end of the text follows the colon ("In JavaScript: use let"). A URL
/// that markup delimits by whitespace ends at the colon there, and one that
/// may hold a space starts at its delimiter, not after a word.
///
/// `text` is the text before whitespace runs are collapsed: a tab or a line
/// break before the scheme starts a value, which a space after a letter does
/// not.
pub(super) fn has_script_scheme(text: &[u8]) -> bool {
    text.windows(SCRIPT_SCHEME.len())
        .enumerate()
        .any(|(at, window)| window == SCRIPT_SCHEME && !inside_a_sentence(text, at))
}

/// Whether the `javascript:` at `at` follows a letter and spaces and
/// precedes whitespace or the end of `text`.
fn inside_a_sentence(text: &[u8], at: usize) -> bool {
    let (before, scheme) = text.split_at(at);
    sentence_context(before, scheme.get(SCRIPT_SCHEME.len()).copied())
}

/// Whether a scheme between `before` and the byte `after` it (`None` at the
/// end of the text) stands inside a sentence: after a letter and one or
/// more spaces, and before whitespace or the end of the text. It reads only
/// the end of `before`, so judging every scheme of a text stays linear.
pub(super) fn sentence_context(before: &[u8], after: Option<u8>) -> bool {
    if after.is_some_and(|byte| !byte.is_ascii_whitespace()) {
        return false;
    }
    let word = before.trim_ascii_end();
    // Only spaces may separate the word: `trim_ascii_end` also removes the
    // tabs and line breaks that start a value.
    before
        .get(word.len()..)
        .is_some_and(|gap| !gap.is_empty() && gap.iter().all(|byte| *byte == b' '))
        && last_char(word).is_some_and(char::is_alphabetic)
}

/// The last character of `text`, which is UTF-8 except, at most, for a
/// first character cut by the caller.
fn last_char(text: &[u8]) -> Option<char> {
    let tail = text.get(text.len().saturating_sub(4)..)?;
    String::from_utf8_lossy(tail).chars().next_back()
}

/// The paths by which Rust source names a `Duration` constructor.
const DURATION_CONSTRUCTORS: &[&[u8]] = &[
    b"duration::from_",
    b"time::duration::from_",
    b"std::time::duration::from_",
    b"core::time::duration::from_",
    b"tokio::time::duration::from_",
];

/// Whether `text` starts with the SQL probe `sleep(`.
///
/// One argument makes it Rust source instead: a `Duration` constructor
/// (`sleep(Duration::from_millis(10))`, `sleep(std::time::Duration::from_secs(1))`).
/// No SQL dialect runs that: where `::` is a cast, `from_millis(10)` would
/// have to be a type, and elsewhere `::` does not parse. A number, a variable
/// or any other expression as the argument is a probe (`sleep(5)`,
/// `sleep(if(1=1,5,0))`), and so is a space before the argument.
pub(super) fn sleep_probe(text: &[u8]) -> bool {
    text.strip_prefix(b"sleep(")
        .is_some_and(|argument| !is_duration_constructor(argument))
}

/// `duration::from_<unit>(` behind one of [`DURATION_CONSTRUCTORS`].
fn is_duration_constructor(argument: &[u8]) -> bool {
    DURATION_CONSTRUCTORS.iter().any(|path| {
        argument.strip_prefix(*path).is_some_and(|unit| {
            let name = unit
                .iter()
                .take_while(|byte| {
                    byte.is_ascii_lowercase() || byte.is_ascii_digit() || **byte == b'_'
                })
                .count();
            name > 0 && unit.get(name) == Some(&b'(')
        })
    })
}

#[cfg(test)]
#[path = "context_tests.rs"]
pub(super) mod tests;
