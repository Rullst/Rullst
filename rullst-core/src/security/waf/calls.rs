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

use super::detect::word_at;
use super::pairs::{first_word, pair_at};
use super::prose::is_prose;
use super::separators::{DIALECTS, Run, Separators, is_space};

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
    matches!(rest.first(), Some(b'(' | b'/' | b'-' | b'#'))
}

/// Whether `text`, read before whitespace is collapsed, holds one of the
/// calls or, if `pairs`, one of the word pairs of the `pairs` module, as one
/// of the dialects reads it.
pub(super) fn refused(text: &[u8], pairs: bool) -> bool {
    let candidate = |at: usize| {
        function_at(text, at).is_some()
            || escaped_identifier(text, at).is_some()
            || (pairs && first_word(text, at))
    };
    let Some(first) = (0..text.len()).find(|at| candidate(*at)) else {
        return false;
    };
    let mut separators = Separators::of(text, first);
    (first..text.len()).any(|at| {
        if !candidate(at) {
            return false;
        }
        separators.forget_before(at);
        separators.same_for_all();
        DIALECTS.into_iter().any(|dialect| {
            if dialect != DIALECTS[0] && separators.same_for_all() {
                return false;
            }
            let run = |at: usize| separators.at(dialect, at);
            function_at(text, at)
                .is_some_and(|(function, end)| calls(text, &run, function, at, end))
                || escaped_identifier(text, at).is_some_and(|end| calls_escaped(text, &run, end))
                || (pairs && pair_at(text, &run, at))
        })
    })
}

/// Whether `text[start..end]`, the name of `function`, is called as a probe
/// calls it.
fn calls(
    text: &[u8],
    run: &impl Fn(usize) -> Run,
    function: Function,
    start: usize,
    end: usize,
) -> bool {
    let quote = identifier_quote(text, start, end);
    let separators = run(end + usize::from(quote.is_some()));
    if separators.executable {
        // What it holds may be the call itself, by the server's version.
        return true;
    }
    if text.get(separators.end()) != Some(&b'(') {
        return false;
    }
    match (function, quote) {
        // PostgreSQL quotes names with `"` only; in backticks prose cites it.
        (Function::PgSleep, None | Some(b'"')) => return true,
        // Without a separator it is a signature of 13.0.0 or none.
        (_, None) if separators.end() == end => return false,
        _ => {}
    }
    let benchmark = function == Function::Benchmark;
    let start = separators.end() + 1;
    // Most arguments are decided by their first words.
    let prose = argument::<16>(text, run, start, benchmark)
        .or_else(|| argument::<ARGUMENT_WINDOW>(text, run, start, benchmark));
    prose != Some(true)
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
fn calls_escaped(text: &[u8], run: &impl Fn(usize) -> Run, end: usize) -> bool {
    let mut open = run(end).end();
    if let Some(clause) = word_at(text, open, "uescape") {
        let quote = run(clause).end();
        let closing = text
            .get(quote + 1..)
            .and_then(|rest| rest.iter().take(8).position(|byte| *byte == b'\''));
        if text.get(quote) == Some(&b'\'')
            && let Some(length) = closing
        {
            // `''''` cannot name the character: a quote is not allowed.
            open = run(quote + 1 + length + 1).end();
        }
    }
    text.get(open) == Some(&b'(')
}

/// The quote around the name, a backtick or a double quote.
fn identifier_quote(text: &[u8], start: usize, end: usize) -> Option<u8> {
    let before = *text.get(start.checked_sub(1)?)?;
    (matches!(before, b'`' | b'"') && text.get(end) == Some(&before)).then_some(before)
}

/// How many bytes of an argument [`is_prose`] reads; what is undecided there
/// is not prose.
const ARGUMENT_WINDOW: usize = 64;

/// Whether the argument at `at` is prose, judged by its first `N` bytes with
/// each run of separators as one space. `None` when those do not decide it.
fn argument<const N: usize>(
    text: &[u8],
    run: &impl Fn(usize) -> Run,
    mut at: usize,
    benchmark: bool,
) -> Option<bool> {
    let mut read = [0; N];
    let mut length = 0;
    let mut cut = false;
    while let Some(&byte) = text.get(at) {
        let Some(place) = read.get_mut(length) else {
            cut = true;
            break;
        };
        length += 1;
        let separators = if is_space(byte) || matches!(byte, b'/' | b'-' | b'#') {
            run(at)
        } else {
            Run::none(at)
        };
        if separators.executable {
            return Some(false);
        }
        if separators.end() > at {
            *place = b' ';
            at = separators.end();
        } else {
            *place = byte;
            at += 1;
            if byte == b')' {
                break;
            }
        }
    }
    is_prose(read.get(..length)?, cut, benchmark)
}

#[cfg(test)]
#[path = "calls_tests.rs"]
mod tests;
