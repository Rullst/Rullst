//! `truncate` with the tables it empties and without the word `table`, which
//! MySQL, MariaDB and PostgreSQL leave out, for
//! [`Ruleset::V13_1`](super::Ruleset::V13_1) only.
//!
//! "; truncate the list" is ordinary English, so the names must be all that
//! the statement holds: behind them only an option or the statement's end.

use super::detect::{is_word_byte, word_at};

/// How many tables one statement is read with, and how many options.
const TABLES: usize = 16;
const OPTIONS: usize = 3;

/// How long a name in quotes may be.
const QUOTED: usize = 128;

/// Whether the text at `at`, behind `truncate`, names tables and ends there.
/// `skip` finds the offset after the separators at an offset.
pub(super) fn empties_tables(text: &[u8], skip: &impl Fn(usize) -> usize, at: usize) -> bool {
    let mut at = skip(at);
    if let Some(end) = word_at(text, at, "only") {
        at = skip(end);
        // `only (a)`
        if text.get(at) == Some(&b'(') {
            return name_end(text, skip, skip(at + 1))
                .is_some_and(|(_, end)| text.get(skip(end)) == Some(&b')'));
        }
    }
    for _ in 0..TABLES {
        let Some((_, end)) = name_end(text, skip, at) else {
            return false;
        };
        // PostgreSQL writes `name *` for a table with its descendants.
        at = skip(end);
        if text.get(at) == Some(&b'*') && text.get(at + 1) != Some(&b'/') {
            at = skip(at + 1);
        }
        if text.get(at) != Some(&b',') {
            return ends(text, skip, at);
        }
        at = skip(at + 1);
    }
    true
}

/// Where the last part of a table name with its qualifiers starts, and the
/// offset after it.
pub(super) fn name_end(
    text: &[u8],
    skip: &impl Fn(usize) -> usize,
    at: usize,
) -> Option<(usize, usize)> {
    // MariaDB reads `.a` as a table of the current database.
    let first = text.get(at).filter(|byte| **byte == b'.');
    let mut last = first.map_or(at, |_| skip(at + 1));
    let mut end = part_end(text, last)?;
    // A server, a database, a schema and a table at most.
    for _ in 0..3 {
        let dot = skip(end);
        if text.get(dot) != Some(&b'.') {
            break;
        }
        let part = skip(dot + 1);
        // `a.*` ends before the point.
        let Some(part_end) = part_end(text, part) else {
            break;
        };
        (last, end) = (part, part_end);
    }
    Some((last, end))
}

/// The offset after one name, in quotes or not. Digits alone are none.
fn part_end(text: &[u8], at: usize) -> Option<usize> {
    let rest = text.get(at..)?;
    let rest = rest
        .strip_prefix(b"u&")
        .filter(|name| name.starts_with(b"\""))
        .unwrap_or(rest);
    let start = text.len() - rest.len();
    if let Some(quote @ (b'`' | b'"')) = rest.first() {
        let length = rest
            .iter()
            .skip(1)
            .take(QUOTED)
            .position(|byte| byte == quote)?;
        return (length > 0).then_some(start + length + 2);
    }
    let length = rest
        .iter()
        .take_while(|byte| is_word_byte(**byte) || **byte == b'$')
        .count();
    rest.iter()
        .take(length)
        .any(|byte| !byte.is_ascii_digit())
        .then_some(start + length)
}

/// Whether the statement ends at `at`, behind at most a few options.
pub(super) fn ends(text: &[u8], skip: &impl Fn(usize) -> usize, mut at: usize) -> bool {
    for _ in 0..OPTIONS {
        let option = ["cascade", "restrict", "nowait"]
            .iter()
            .find_map(|word| word_at(text, at, word))
            .or_else(|| {
                let end = word_at(text, at, "restart").or_else(|| word_at(text, at, "continue"))?;
                word_at(text, skip(end), "identity")
            })
            .or_else(|| {
                let start = skip(word_at(text, at, "wait")?);
                let digits = text
                    .iter()
                    .skip(start)
                    .take_while(|byte| byte.is_ascii_digit());
                Some(start + digits.count()).filter(|end| *end > start)
            });
        let Some(end) = option else {
            break;
        };
        at = skip(end);
    }
    // A comment may hide what is left of the query.
    match text.get(at..) {
        None | Some([] | [b';' | b'#', ..]) => true,
        Some([b'-', b'-', ..] | [b'/', b'*', ..] | [b'*', b'/', ..]) => true,
        Some(_) => false,
    }
}

#[cfg(test)]
#[path = "truncate_tests.rs"]
mod tests;
