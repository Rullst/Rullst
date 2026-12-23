//! The word pairs of the signatures (`union select`, `; drop table`) with a
//! comment between the words that the detector does not erase: a line comment
//! or a comment inside a comment. For
//! [`Ruleset::V13_1`](super::Ruleset::V13_1) only.
//!
//! A comment that a server may execute counts both as one it skips and as one
//! whose content it reads.
//!
//! So does a number that MySQL drops (`union 1.e(select 1)`).
//!
//! Without a comment the detector's own scan judges the pair, so a comment is
//! required here. The forms of the `statements` module are read again when a
//! statement may hold one: a comment that one server skips another executes.

use super::clause::is_glued_to_a_value;
use super::detect::{
    SCHEMA_OBJECTS, STATEMENT_VERB_STARTS, is_word_byte, run_end, skip_spaces, verb_at, word_at,
};
use super::forms::forms_of;
use super::separators::{dropped_number, is_space};
use super::source::Source;
use super::versions::starts_statement;

/// Whether a comment follows the first word of a pair, or a `;` or the verb
/// behind it, at `at` in the collapsed text: the cheap test in the detector's
/// one scan, without which [`pair_at`] finds nothing.
pub(super) fn may_be_split(text: &[u8], at: usize) -> bool {
    let comment = |at: usize| meets_comment(text, skip_spaces(text, at));
    if !first_word(text, at) {
        return false;
    }
    let letters = |at: usize| run_end(text, at, |byte| byte.is_ascii_lowercase());
    match text[at] {
        b';' => {
            let verb = skip_spaces(text, at + 1);
            if comment(verb) {
                return true;
            }
            // The name after `update` stands between two gaps. Behind other
            // words the detector looks for a comment as it reads them.
            comment(letters(verb)) || word_at(text, verb, "update").is_some()
        }
        b'u' => {
            let open = |at: usize| run_end(text, at, |byte| matches!(byte, b' ' | b'('));
            let next = open(at + "union".len());
            let quantified = open(letters(next));
            comment(next)
                || comment(quantified)
                || dropped_number(text, next).is_some()
                || dropped_number(text, quantified).is_some()
        }
        _ => comment(letters(at)),
    }
}

/// Whether a comment starts at `at`, or one that a server executes ends there.
pub(super) fn meets_comment(text: &[u8], at: usize) -> bool {
    matches!(
        text.get(at..),
        Some([b'/', b'*', ..] | [b'*', b'/', ..] | [b'-', b'-', ..] | [b'#', ..])
    )
}

/// Whether the first word of a pair, or the `;` before a statement, stands at
/// `at`.
pub(super) fn first_word(text: &[u8], at: usize) -> bool {
    match text.get(at) {
        Some(b';') => may_start_statement(text.get(at + 1..).unwrap_or_default()),
        Some(b'u') => word_at(text, at, "union").is_some() && starts_word(text, at),
        Some(b'i') => word_at(text, at, "into").is_some() && starts_word(text, at),
        Some(b'w') => word_at(text, at, "waitfor").is_some(),
        _ => false,
    }
}

/// Whether a separator, a `(` or the first letters of a verb follow a `;`: a crafted
/// body may hold one at every other byte.
fn may_start_statement(text: &[u8]) -> bool {
    match text {
        [first, second, ..] if first.is_ascii_lowercase() => {
            STATEMENT_VERB_STARTS.contains(first) && second.is_ascii_lowercase()
        }
        [first, ..] => is_space(*first) || b"/-#*(".contains(first),
        [] => false,
    }
}

/// How many places behind a gap are read.
const PLACES: usize = 8;

/// The places at which the text may go on behind a gap: a server reads an
/// executable comment or skips it, by its version, so there may be several.
struct Gap {
    places: [usize; PLACES],
    length: usize,
    /// Whether the gap holds a comment.
    comment: bool,
    /// Whether it holds more than is read, which no prose does.
    beyond: bool,
}

impl Gap {
    fn at(source: Source<'_>, start: usize) -> Self {
        let mut gap = Self {
            places: [0; PLACES],
            length: 0,
            comment: false,
            beyond: false,
        };
        // Nearly every gap leads to one place.
        let mut first = source.run(start);
        for _ in 0..PLACES {
            gap.comment |= first.comment;
            if first.executable().is_some() {
                break;
            }
            if !source.closes_comment(first.end()) {
                gap.places[0] = first.end();
                gap.length = 1;
                return gap;
            }
            // The end of an executable comment that was read.
            gap.comment = true;
            first = source.run(first.end() + 2);
        }
        // Offsets still to read: at most the content of each comment and
        // what follows it.
        let mut open = [start; PLACES];
        let mut left = 1;
        for _ in 0..2 * PLACES {
            if left == 0 || gap.beyond {
                break;
            }
            left -= 1;
            let at = open[left];
            let read = source.run(at);
            gap.comment |= read.comment;
            let mut push = |at: usize| match open.get_mut(left) {
                Some(place) => {
                    *place = at;
                    left += 1;
                }
                None => gap.beyond = true,
            };
            if let Some(opener) = read.executable()
                && let Some(content) = source.executable_content(opener)
            {
                push(content);
                // It ends, or no comment was found.
                let Some(end) = source.behind_close(content) else {
                    continue;
                };
                push(end);
                // MySQL and MariaDB may end a skipped comment behind those in
                // it, and PostgreSQL does.
                let skipped = source.behind_skipped(content);
                if skipped != end {
                    push(skipped);
                }
                if source.run(end).end() != read.end() {
                    push(read.end());
                }
            } else if source.closes_comment(read.end()) {
                // The end of an executable comment that was read.
                gap.comment = true;
                push(read.end() + 2);
            } else {
                match gap.places.get_mut(gap.length) {
                    Some(place) => {
                        *place = read.end();
                        gap.length += 1;
                    }
                    None => gap.beyond = true,
                }
            }
        }
        gap.beyond |= left > 0;
        gap
    }

    /// Whether `test` holds at one of the places.
    fn leads_to(&self, test: impl Fn(usize) -> bool) -> bool {
        self.beyond || self.places.iter().take(self.length).any(|at| test(*at))
    }
}

/// Whether a pair with a comment inside starts at `at`.
pub(super) fn pair_at(source: Source<'_>, at: usize) -> bool {
    let text = source.text;
    if !first_word(text, at) {
        return false;
    }
    let then = |first: &str, seconds: &[&str]| {
        let gap = Gap::at(source, at + first.len());
        gap.comment && gap.leads_to(|at| any_word(text, at, seconds).is_some())
    };
    match text[at] {
        b';' => {
            if !may_hold_comment(source, at + 1) {
                return false;
            }
            let before = Gap::at(source, at + 1);
            let starts = |byte: &u8| *byte == b'(' || STATEMENT_VERB_STARTS.contains(byte);
            before.leads_to(|at| text.get(at).is_some_and(starts))
                && (statement(source, at + 1, &before) || starts_statement(source, at + 1))
        }
        b'u' => union_select(source, at + "union".len()),
        b'i' => then("into", &["outfile", "dumpfile"]),
        _ => then("waitfor", &["delay", "time"]),
    }
}

/// Whether `at` starts a word: `/*!50000union` does, behind the version, and
/// so does a word glued to a number.
fn starts_word(text: &[u8], at: usize) -> bool {
    let before = &text[..at];
    let version = before
        .iter()
        .rev()
        .take(8)
        .take_while(|byte| byte.is_ascii_digit());
    if before[..at - version.count()].ends_with(b"!") {
        return true;
    }
    !at.checked_sub(1)
        .and_then(|before| text.get(before))
        .is_some_and(|byte| is_word_byte(*byte))
        || is_glued_to_a_value(text, at)
}

fn any_word(text: &[u8], at: usize, words: &[&str]) -> Option<usize> {
    words.iter().find_map(|word| word_at(text, at, word))
}

/// How many steps are read between `union` and `select`; more is no prose.
const UNION_STEPS: usize = 64;

/// `union`, then `all` or `distinct` or neither, then `select`, with
/// separators and opening parentheses between them.
fn union_select(source: Source<'_>, at: usize) -> bool {
    let text = source.text;
    // Offsets to read, each with whether a comment and a quantifier stood
    // before it.
    let mut open = [(at, false, false); PLACES];
    let mut left = 1;
    for _ in 0..UNION_STEPS {
        if left == 0 {
            return false;
        }
        left -= 1;
        let (at, comment, quantified) = open[left];
        let gap = Gap::at(source, at);
        let comment = comment || gap.comment;
        if comment && gap.leads_to(|at| word_at(text, at, "select").is_some()) {
            return true;
        }
        for at in gap.places.into_iter().take(gap.length) {
            let next = if text.get(at) == Some(&b'(') {
                (at + 1, comment, quantified)
            } else if let Some(end) = source.dropped_number(at) {
                // Hides the pair as a comment does.
                (end, true, quantified)
            } else if let Some(end) = any_word(text, at, &["all", "distinct"])
                && !quantified
            {
                (end, comment, true)
            } else {
                continue;
            };
            let Some(place) = open.get_mut(left) else {
                return true;
            };
            *place = next;
            left += 1;
        }
    }
    // A chain of parentheses alone is judged by the detector's scan.
    open.iter().take(left).any(|(_, comment, _)| *comment)
}

/// The longest table name read after `update`.
const NAME_WINDOW: usize = 128;

/// A second statement behind the `;` before `at`: its verb and what must
/// follow it, with a comment before or after the verb.
fn statement(source: Source<'_>, at: usize, before: &Gap) -> bool {
    let text = source.text;
    (before.beyond && before.comment)
        || before.places.iter().take(before.length).any(|next| {
            text.get(*next)
                .is_some_and(|byte| STATEMENT_VERB_STARTS.contains(byte))
                && statement_at(source, at, *next, before.comment)
        })
}

/// Whether a `#` is the first byte but whitespace from `at`.
fn starts_with_hash(source: Source<'_>, at: usize) -> bool {
    let rest = source.text.get(at..).unwrap_or_default();
    rest.get(source.budget.run_length(rest, is_space)) == Some(&b'#')
}

/// The statement whose verb starts at `at`, behind a `;` before `from`;
/// `split` says that a comment stands between them.
fn statement_at(source: Source<'_>, from: usize, at: usize, split: bool) -> bool {
    let text = source.text;
    let (verb, end) = verb_at(text, at);
    if forms_of(verb).is_empty() && !matches!(verb, b"declare" | b"exec" | b"shutdown") {
        return false;
    }
    let gap = Gap::at(source, end);
    let then = |test: &dyn Fn(usize) -> bool| (split || gap.comment) && gap.leads_to(test);
    let words = |seconds: &[&str]| then(&|at| any_word(text, at, seconds).is_some());
    let byte_of = |at: usize, bytes: &[u8]| text.get(at).is_some_and(|byte| bytes.contains(byte));
    match verb {
        b"drop" | b"create" | b"alter" => words(SCHEMA_OBJECTS),
        b"truncate" => words(&["table"]),
        b"delete" => words(&["from"]),
        b"insert" => words(&["into"]),
        b"declare" => then(&|at| byte_of(at, b"@")),
        b"select" => then(&|at| byte_of(at, b"*@('\"0123456789")),
        // Neither of these is prose, but a shell script holds `; # …` and
        // then `exec`, and C and Perl `shutdown` with an argument. Only SQL
        // Server knows `exec`, and it has no `#` comment.
        b"exec" => split && !starts_with_hash(source, from),
        b"shutdown" => {
            let next = source.run(end);
            split
                && (next.comment
                    || text
                        .get(next.end())
                        .is_none_or(|byte| b";'\"*-#/".contains(byte))
                    || word_at(text, next.end(), "with").is_some())
        }
        b"update" => {
            gap.leads_to(|at| {
                let name = text
                    .iter()
                    .skip(at)
                    .take(NAME_WINDOW)
                    .take_while(|byte| is_word_byte(**byte) || **byte == b'.')
                    .count();
                // Without a name it is empty, and no `set` follows.
                let set = Gap::at(source, at + name);
                (split || gap.comment || set.comment)
                    && set.leads_to(|at| word_at(text, at, "set").is_some())
            })
        }
        _ => false,
    }
}

/// Whether the statement behind the `;` before `at` may hold a comment. The
/// detector has read one that does not, but for a `;` in quotes.
fn may_hold_comment(source: Source<'_>, at: usize) -> bool {
    let rest = source.text.get(at..).unwrap_or_default();
    let length = source
        .budget
        .run_length(rest, |byte| !b";#-/*`\"'".contains(&byte));
    rest.get(length).is_some_and(|byte| *byte != b';')
}

#[cfg(test)]
#[path = "pairs_tests.rs"]
mod tests;
