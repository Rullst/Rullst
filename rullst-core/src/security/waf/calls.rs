//! Calls of SQL delay and file functions whose name and parenthesis 13.0.0
//! does not see together, for [`Ruleset::V13_1`](super::Ruleset::V13_1) only.
//!
//! A database skips whitespace and comments between a function name and its
//! parenthesis and, for some names, accepts them in identifier quotes. The
//! detector reads the text with whitespace collapsed and closed comments
//! erased, which misses a comment inside a comment, a line comment and quotes.
//! Here each name is found in the text as it arrived, and what separates it
//! from its parenthesis is read from there, as the database reads it.
//!
//! Such text is also ordinary prose ("our benchmark (see below)"), so the
//! argument decides: the `prose` module recognises prose, and everything else
//! refuses the text. PostgreSQL's delay functions are refused with any
//! argument, except in the backticks in which Markdown cites them.

use super::budget::Budget;
use super::clause::continues_a_condition;
use super::detect::word_at;
use super::pairs::{first_word, pair_at};
use super::prose::{Reading, Rest, read};
use super::separators::{DIALECTS, Run, Separators, executable_content, is_space};
use super::source::Source;

/// A function that a probe calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Function {
    Sleep,
    /// `pg_sleep`, `pg_sleep_for` and `pg_sleep_until`.
    PgSleep,
    Benchmark,
    LoadFile,
}

/// The function whose name starts at `at`, and the offset after the name.
/// None but PostgreSQL's may continue a word (`asleep`, `download_file`).
fn function_at(text: &[u8], at: usize) -> Option<(Function, usize)> {
    let rest = text.get(at..)?;
    let (function, name): (_, &[u8]) = match rest.first()? {
        b's' => (Function::Sleep, b"sleep"),
        b'b' => (Function::Benchmark, b"benchmark"),
        b'l' => (Function::LoadFile, b"load_file"),
        b'p' => (Function::PgSleep, b"pg_sleep"),
        _ => return None,
    };
    let after = rest.strip_prefix(name)?;
    let continues_a_word = at > 0
        && text
            .get(at - 1)
            .is_some_and(|byte| byte.is_ascii_alphabetic() || !byte.is_ascii());
    if continues_a_word && function != Function::PgSleep {
        return None;
    }
    let suffix = [b"_for".as_slice(), b"_until"]
        .into_iter()
        .find(|suffix| function == Function::PgSleep && after.starts_with(suffix))
        .map_or(0, <[u8]>::len);
    Some((function, at + name.len() + suffix))
}

/// Whether [`refused`] may find something at `at`: one of the functions with
/// what separates it from its parenthesis, or an escaped identifier. The
/// cheap test in the detector's one scan, on the collapsed text.
pub(super) fn needs_a_look(text: &[u8], at: usize) -> bool {
    if escaped_identifier(text, at).is_some() {
        return true;
    }
    let Some((_, end)) = function_at(text, at) else {
        return false;
    };
    let mut rest = text.get(end..).unwrap_or_default();
    if let [b'`' | b'"', tail @ ..] = rest {
        rest = tail;
    }
    if let [b' ', tail @ ..] = rest {
        rest = tail;
    }
    matches!(
        rest.first(),
        Some(b'(' | b'/' | b'-' | b'#' | b'*' | b'.' | b'0'..=b'9')
    )
}

/// Whether `text`, read before whitespace is collapsed, holds one of the
/// calls or, if `pairs`, one of the word pairs of the `pairs` module, as one
/// of the dialects reads it; so does one that spends the `budget`.
pub(super) fn refused(text: &[u8], pairs: bool, budget: &Budget) -> bool {
    let Some(first) = (0..text.len()).find(|at| Candidate::at(text, *at, pairs).is_some()) else {
        return false;
    };
    let mut separators = Separators::of(text, first);
    // The last name whose arguments are words and that no condition precedes.
    let mut judged = None;
    (first..text.len()).any(|at| {
        let Some(candidate) = Candidate::at(text, at, pairs) else {
            return false;
        };
        separators.forget_before(at);
        separators.same_for_all();
        DIALECTS.into_iter().any(|dialect| {
            if dialect != DIALECTS[0] && separators.same_for_all() {
                return false;
            }
            let source = Source::new(text, &separators, dialect, budget);
            let found = match candidate {
                Candidate::Function(function, end) => match reading(source, function, at, end) {
                    Reading::Prose => false,
                    Reading::Call => true,
                    Reading::Words => {
                        let quote = usize::from(identifier_quote(text, at, end).is_some());
                        let condition = continues_a_condition(text, at - quote, judged, budget);
                        judged = Some(at);
                        condition
                    }
                },
                Candidate::Escaped(end) => calls_escaped(source, end),
                Candidate::Pair => pair_at(source, at),
            };
            found || budget.is_spent()
        })
    })
}

/// What [`refused`] judges at an offset, with where a name ends.
#[derive(Clone, Copy)]
enum Candidate {
    Function(Function, usize),
    Escaped(usize),
    Pair,
}

impl Candidate {
    fn at(text: &[u8], at: usize, pairs: bool) -> Option<Self> {
        match text.get(at)? {
            b's' | b'b' | b'l' | b'p' => {
                function_at(text, at).map(|(function, end)| Self::Function(function, end))
            }
            b'u' if text.get(at + 1) == Some(&b'&') => {
                escaped_identifier(text, at).map(Self::Escaped)
            }
            b';' | b'u' | b'i' | b'w' => (pairs && first_word(text, at)).then_some(Self::Pair),
            _ => None,
        }
    }
}

/// How the name `text[start..end]` of `function` and what follows it read:
/// prose, too, when no call follows.
fn reading(source: Source<'_>, function: Function, start: usize, end: usize) -> Reading {
    let text = source.text;
    let quote = identifier_quote(text, start, end);
    let separators = source.run(end + usize::from(quote.is_some()));
    // Whether a parenthesis, or a comment that may hold it, follows.
    let opens = |separators: Run| {
        let at = source
            .dropped_number(separators.end())
            .unwrap_or(separators.end());
        separators.executable().is_some() || text.get(at) == Some(&b'(')
    };
    if separators.executable().is_some()
        || (text.get(separators.end()) != Some(&b'(') && opens(separators))
        || (ends_executable(text, start, separators.end())
            && opens(source.run(separators.end() + 2)))
    {
        return Reading::Call;
    }
    if text.get(separators.end()) != Some(&b'(') {
        return Reading::Prose;
    }
    match (function, quote) {
        // PostgreSQL quotes names with `"` only; in backticks prose cites it.
        (Function::PgSleep, None | Some(b'"')) => return Reading::Call,
        // Without a separator it is a signature of 13.0.0 or none.
        (_, None) if separators.end() == end => return Reading::Prose,
        _ => {}
    }
    let benchmark = function == Function::Benchmark;
    argument(source, separators.end() + 1, benchmark)
}

/// How far back the start of such a comment is looked for.
const COMMENT_WINDOW: usize = 256;

/// Whether the name at `start` is the last word of a comment that a server
/// may execute and that ends at `end`; one that starts too far back counts.
fn ends_executable(text: &[u8], start: usize, end: usize) -> bool {
    if !text.get(end..).is_some_and(|rest| rest.starts_with(b"*/")) {
        return false;
    }
    for at in (start.saturating_sub(COMMENT_WINDOW)..start).rev() {
        if text[at..].starts_with(b"*/") {
            return false;
        }
        if executable_content(text, at).is_some() {
            return true;
        }
    }
    start > COMMENT_WINDOW
}

/// The longest escaped identifier read: every letter of the longest name as
/// `\+000070` is shorter.
const ESCAPED_WINDOW: usize = 128;

/// The offset after an identifier of PostgreSQL that may hold escapes
/// (`u&"pg\005fsleep"`), when one starts at `at`.
fn escaped_identifier(text: &[u8], at: usize) -> Option<usize> {
    if text.get(at) != Some(&b'u') {
        return None;
    }
    let name = text.get(at..)?.strip_prefix(b"u&\"")?;
    let length = name
        .iter()
        .take(ESCAPED_WINDOW)
        .position(|byte| *byte == b'"')?;
    Some(at + 3 + length + 1)
}

/// Whether the escaped identifier that ends at `end` is called, with or
/// without the clause that names its escape character. Prose has neither, so
/// the name is not decoded.
fn calls_escaped(source: Source<'_>, end: usize) -> bool {
    let text = source.text;
    let mut open = source.run(end).end();
    if let Some(clause) = word_at(text, open, "uescape") {
        let quote = source.run(clause).end();
        let closing = text
            .get(quote + 1..)
            .and_then(|rest| rest.iter().take(8).position(|byte| *byte == b'\''));
        if text.get(quote) == Some(&b'\'')
            && let Some(length) = closing
        {
            // `''''` cannot name the character: a quote is not allowed.
            open = source.run(quote + 1 + length + 1).end();
        }
    }
    text.get(open) == Some(&b'(')
}

/// The quote around the name, a backtick or a double quote.
fn identifier_quote(text: &[u8], start: usize, end: usize) -> Option<u8> {
    let before = *text.get(start.checked_sub(1)?)?;
    (matches!(before, b'`' | b'"') && text.get(end) == Some(&before)).then_some(before)
}

/// How many bytes of an argument are read; one that is undecided there is a
/// call.
const ARGUMENT_WINDOW: usize = 64;

/// Nearly all prose is decided by its first bytes.
const FIRST_BYTES: usize = 16;

/// How many comments of an argument are read; prose hardly has one.
const ARGUMENT_COMMENTS: usize = 4;

/// How the argument at `at` reads, by its first bytes with each run of
/// separators as one space.
fn argument(source: Source<'_>, mut at: usize, benchmark: bool) -> Reading {
    let text = source.text;
    let mut bytes = [0; ARGUMENT_WINDOW];
    let mut length = 0;
    let mut comments = 0;
    let mut after = Rest::Read;
    while let Some(&byte) = text.get(at) {
        if length == FIRST_BYTES
            && read(&bytes[..length], Rest::Unread, benchmark) == Reading::Prose
        {
            return Reading::Prose;
        }
        let Some(place) = bytes.get_mut(length) else {
            after = Rest::Cut;
            break;
        };
        length += 1;
        let separators = if is_space(byte) || matches!(byte, b'/' | b'-' | b'#') {
            source.run(at)
        } else {
            Run::none(at)
        };
        if separators.executable().is_some() {
            return Reading::Call;
        }
        if separators.end() > at {
            *place = b' ';
            at = separators.end();
            comments += usize::from(separators.comment);
            if comments > ARGUMENT_COMMENTS {
                after = Rest::Cut;
                break;
            }
        } else {
            *place = byte;
            at += 1;
            // No prose holds these: the rest need not be read.
            if matches!(byte, b')' | b'(' | b'\\' | b'@' | b'`' | b'{' | b'|' | b'^') {
                break;
            }
        }
    }
    read(bytes.get(..length).unwrap_or_default(), after, benchmark)
}

#[cfg(test)]
#[path = "calls_tests.rs"]
mod tests;
