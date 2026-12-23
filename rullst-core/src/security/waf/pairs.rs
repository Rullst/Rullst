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

use std::cell::Cell;

use super::clause::is_glued_to_a_value;
use super::detect::{
    SCHEMA_OBJECTS, STATEMENT_VERB_STARTS, is_word_byte, run_end, skip_spaces, verb_at, word_at,
};
use super::forms::{Form, forms_of};
use super::separators::{Run, dropped_number, executable_content, is_space};
use super::statements::completes;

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

/// Whether a separator or the first letters of a verb follow a `;`: a crafted
/// body may hold one at every other byte.
fn may_start_statement(text: &[u8]) -> bool {
    match text {
        [first, second, ..] if first.is_ascii_lowercase() => {
            STATEMENT_VERB_STARTS.contains(first) && second.is_ascii_lowercase()
        }
        [first, ..] => is_space(*first) || b"/-#*".contains(first),
        [] => false,
    }
}

/// How many places behind a gap are read.
const PLACES: usize = 8;

/// The longest executable comment read as skipped.
const COMMENT: usize = 256;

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
    fn at(text: &[u8], run: &impl Fn(usize) -> Run, start: usize) -> Self {
        let mut gap = Self {
            places: [0; PLACES],
            length: 0,
            comment: false,
            beyond: false,
        };
        // Nearly every gap leads to one place.
        let mut first = run(start);
        for _ in 0..PLACES {
            gap.comment |= first.comment;
            if first.executable().is_some() {
                break;
            }
            if !text
                .get(first.end()..)
                .is_some_and(|rest| rest.starts_with(b"*/"))
            {
                gap.places[0] = first.end();
                gap.length = 1;
                return gap;
            }
            // The end of an executable comment that was read.
            gap.comment = true;
            first = run(first.end() + 2);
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
            let read = run(at);
            gap.comment |= read.comment;
            let mut push = |at: usize| match open.get_mut(left) {
                Some(place) => {
                    *place = at;
                    left += 1;
                }
                None => gap.beyond = true,
            };
            if let Some(opener) = read.executable()
                && let Some(content) = executable_content(text, opener)
            {
                push(content);
                let end = text
                    .get(content..text.len().min(content + COMMENT))
                    .and_then(|content| content.windows(2).position(|pair| pair == b"*/"));
                match end {
                    Some(end) => {
                        push(content + end + 2);
                        // PostgreSQL ends it behind the comments in it.
                        if run(content + end + 2).end() != read.end() {
                            push(read.end());
                        }
                    }
                    None => gap.beyond = true,
                }
            } else if text
                .get(read.end()..)
                .is_some_and(|rest| rest.starts_with(b"*/"))
            {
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

/// Whether a pair with a comment inside starts at `at`. `run` finds the
/// separators at an offset.
pub(super) fn pair_at(text: &[u8], run: &impl Fn(usize) -> Run, at: usize) -> bool {
    if !first_word(text, at) {
        return false;
    }
    let then = |first: &str, seconds: &[&str]| {
        let gap = Gap::at(text, run, at + first.len());
        gap.comment && gap.leads_to(|at| any_word(text, at, seconds).is_some())
    };
    match text[at] {
        b';' => statement(text, run, at + 1),
        b'u' => union_select(text, run, at + "union".len()),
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
fn union_select(text: &[u8], run: &impl Fn(usize) -> Run, at: usize) -> bool {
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
        let gap = Gap::at(text, run, at);
        let comment = comment || gap.comment;
        if comment && gap.leads_to(|at| word_at(text, at, "select").is_some()) {
            return true;
        }
        for at in gap.places.into_iter().take(gap.length) {
            let next = if text.get(at) == Some(&b'(') {
                (at + 1, comment, quantified)
            } else if let Some(end) = dropped_number(text, at) {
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
fn statement(text: &[u8], run: &impl Fn(usize) -> Run, at: usize) -> bool {
    let before = Gap::at(text, run, at);
    (before.beyond && before.comment)
        || before.places.iter().take(before.length).any(|next| {
            text.get(*next)
                .is_some_and(|byte| STATEMENT_VERB_STARTS.contains(byte))
                && statement_at(text, run, at, *next, before.comment)
        })
}

/// Whether a `#` is the first byte but whitespace from `at`.
fn starts_with_hash(text: &[u8], at: usize) -> bool {
    text.iter().skip(at).find(|byte| !is_space(**byte)) == Some(&b'#')
}

/// The statement whose verb starts at `at`, behind a `;` before `from`;
/// `split` says that a comment stands between them.
fn statement_at(
    text: &[u8],
    run: &impl Fn(usize) -> Run,
    from: usize,
    at: usize,
    split: bool,
) -> bool {
    let (verb, end) = verb_at(text, at);
    let forms = forms_of(verb);
    if forms.is_empty() && !matches!(verb, b"declare" | b"exec" | b"shutdown") {
        return false;
    }
    let gap = Gap::at(text, run, end);
    let then = |test: &dyn Fn(usize) -> bool| (split || gap.comment) && gap.leads_to(test);
    let words = |seconds: &[&str]| then(&|at| any_word(text, at, seconds).is_some());
    let byte_of = |at: usize, bytes: &[u8]| text.get(at).is_some_and(|byte| bytes.contains(byte));
    let recognised = match verb {
        b"drop" | b"create" | b"alter" => words(SCHEMA_OBJECTS),
        b"truncate" => words(&["table"]),
        b"delete" => words(&["from"]),
        b"insert" => words(&["into"]),
        b"declare" => then(&|at| byte_of(at, b"@")),
        b"select" => then(&|at| byte_of(at, b"*@('\"0123456789")),
        // Neither of these is prose, but a shell script holds `; # …` and
        // then `exec`, and C and Perl `shutdown` with an argument. Only SQL
        // Server knows `exec`, and it has no `#` comment.
        b"exec" => split && !starts_with_hash(text, from),
        b"shutdown" => {
            let next = run(end);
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
                let set = Gap::at(text, run, at + name);
                (split || gap.comment || set.comment)
                    && set.leads_to(|at| word_at(text, at, "set").is_some())
            })
        }
        _ => false,
    };
    // The detector has read a statement without a comment, but not a `;` in
    // quotes, up to which one is looked for.
    let may_hold_comment = || {
        let rest = text.iter().skip(end).take_while(|byte| **byte != b';');
        split || rest.copied().any(|byte| b"#-/*`\"'".contains(&byte))
    };
    recognised || (may_hold_comment() && completes_somehow(text, run, &gap, forms, end))
}

/// Whether one of the `forms` stands behind the verb that ends at `end`, as one
/// of the servers reads the comments in it.
fn completes_somehow(
    text: &[u8],
    run: &impl Fn(usize) -> Run,
    gap: &Gap,
    forms: &[Form],
    end: usize,
) -> bool {
    let undecided = Cell::new(false);
    let skip = |at: usize| {
        let Some(run) = separators(text, run, at) else {
            return at;
        };
        let closes = text
            .get(run.end()..)
            .is_some_and(|rest| rest.starts_with(b"*/"));
        undecided.set(undecided.get() || closes || run.executable().is_some());
        run.end()
    };
    gap.leads_to(|at| completes(text, &skip, forms, at))
        || (undecided.get()
            && [Server::MySql, Server::MariaDb].into_iter().any(|server| {
                // As in a [`Gap`], a longer comment is no prose.
                let beyond = Cell::new(false);
                let skip = |at: usize| {
                    server.skip(text, run, at).unwrap_or_else(|| {
                        beyond.set(true);
                        at
                    })
                };
                completes(text, &skip, forms, end) || beyond.get()
            }))
}

/// The separators at `at`, or nothing where neither one nor the end of a
/// comment may start, as at most offsets.
fn separators(text: &[u8], run: &impl Fn(usize) -> Run, at: usize) -> Option<Run> {
    let byte = text.get(at)?;
    (is_space(*byte) || b"#-/*".contains(byte)).then(|| run(at))
}

/// Who executes a comment, by its form and version.
#[derive(Clone, Copy)]
enum Server {
    MySql,
    MariaDb,
}

impl Server {
    /// Whether the comment at `opener`, whose content starts at `content`, is
    /// executed. The versions are those that exist: `/*!99999` is written to
    /// be skipped by all.
    fn executes(self, text: &[u8], opener: usize, content: usize) -> bool {
        let head = text.get(opener..content).unwrap_or_default();
        let version =
            head.iter()
                .filter(|byte| byte.is_ascii_digit())
                .fold(0_u32, |version, digit| {
                    version
                        .saturating_mul(10)
                        .saturating_add(u32::from(digit - b'0'))
                });
        match self {
            Self::MySql => !head.contains(&b'm') && version < 99_000,
            Self::MariaDb => {
                version < 50_700
                    || (100_000..200_000).contains(&version)
                    || (head.contains(&b'm') && version < 99_000)
            }
        }
    }

    /// The offset after the separators at `at`, with the comments that this
    /// server executes read as text; nothing if a comment that it does not is
    /// longer than [`COMMENT`].
    fn skip(self, text: &[u8], run: &impl Fn(usize) -> Run, mut at: usize) -> Option<usize> {
        for _ in 0..PLACES {
            let Some(read) = separators(text, run, at) else {
                break;
            };
            at = if let Some(opener) = read.executable()
                && let Some(content) = executable_content(text, opener)
            {
                if self.executes(text, opener, content) {
                    content
                } else {
                    let end = text
                        .get(content..text.len().min(content + COMMENT))
                        .and_then(|content| content.windows(2).position(|pair| pair == b"*/"));
                    content + end? + 2
                }
            } else if text
                .get(read.end()..)
                .is_some_and(|rest| rest.starts_with(b"*/"))
            {
                read.end() + 2
            } else {
                return Some(read.end());
            };
        }
        Some(at)
    }
}

#[cfg(test)]
#[path = "pairs_tests.rs"]
mod tests;
