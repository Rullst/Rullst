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
//! Such text is also ordinary prose ("our benchmark (see below)"), so
//! outside the forms no prose has, only an argument that a probe passes
//! refuses it.
//!
//! What follows each offset is computed once for the whole text, from its end
//! to its start ([`Separators`]), so the cost is linear however many names
//! and comments a text holds.

use super::additions::{delay_argument, number, quoted_number};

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

/// Whether one of the functions is named at `at`: the cheap test in the
/// detector's one scan, so that [`split_call`] runs only on a text with one.
pub(super) fn names_a_function(text: &[u8], at: usize) -> bool {
    function_at(text, at).is_some()
}

/// Whether `text`, read before whitespace is collapsed, calls one of the
/// functions with separators or identifier quotes between its name and its
/// parenthesis.
pub(super) fn split_call(text: &[u8]) -> bool {
    [Dialect::MySql, Dialect::PostgreSql]
        .into_iter()
        .any(|dialect| {
            let separators = Separators::of(text, dialect);
            (0..text.len()).any(|at| {
                function_at(text, at)
                    .is_some_and(|(function, end)| refuses(text, &separators, function, at, end))
            })
        })
}

/// Whether the call of `function`, whose name is `text[start..end]`, is a
/// probe.
fn refuses(
    text: &[u8],
    separators: &Separators,
    function: Function,
    start: usize,
    end: usize,
) -> bool {
    let quoted = in_identifier_quotes(text, start, end);
    let after_name = end + usize::from(quoted);
    let open = separators.end(after_name);
    if text.get(open) != Some(&b'(') || (open == end && !quoted) {
        // Without a separator it is a signature of 13.0.0 or none.
        return false;
    }
    let argument = argument(text, separators, open + 1);
    let argument = argument.as_slice();
    match function {
        Function::Sleep => delay_argument(argument),
        // A quoted name is also how prose cites it: "`pg_sleep` (a delay)".
        Function::PgSleep => !quoted || delay_argument(argument) || interval(argument),
        Function::Benchmark => benchmark_arguments(argument),
        Function::LoadFile => file_argument(argument),
    }
}

/// Whether the name stands in backticks, double quotes or brackets.
fn in_identifier_quotes(text: &[u8], start: usize, end: usize) -> bool {
    let before = start.checked_sub(1).and_then(|at| text.get(at));
    matches!(
        (before, text.get(end)),
        (Some(b'`'), Some(b'`')) | (Some(b'"'), Some(b'"')) | (Some(b'['), Some(b']'))
    )
}

/// How many bytes of an argument the shapes below read.
const ARGUMENT_WINDOW: usize = 64;

/// The start of the argument at `at`, each run of separators as one space
/// and without the first one.
fn argument(text: &[u8], separators: &Separators, at: usize) -> Vec<u8> {
    let mut at = separators.end(at);
    let mut out = Vec::with_capacity(ARGUMENT_WINDOW);
    while out.len() < ARGUMENT_WINDOW
        && let Some(&byte) = text.get(at)
    {
        let end = separators.end(at);
        if end > at {
            out.push(b' ');
            at = end;
        } else {
            out.push(byte);
            at += 1;
        }
    }
    out
}

fn without_space(text: &[u8]) -> &[u8] {
    text.strip_prefix(b" ").unwrap_or(text)
}

/// What `pg_sleep_for` and `pg_sleep_until` take besides a number: a quoted
/// value, an `interval` or the current time.
fn interval(argument: &[u8]) -> bool {
    [b"'".as_slice(), b"interval '", b"now(", b"clock_timestamp("]
        .iter()
        .any(|start| argument.starts_with(start))
}

/// `benchmark (1000000,md5(1))`: a count that takes measurable time and then
/// an expression. Prose passes: a small count ("benchmark (3, see below)"),
/// a grouped number ("benchmark (100,000 rows)") and words after the comma
/// ("benchmark (1000000, sorted)").
fn benchmark_arguments(argument: &[u8]) -> bool {
    // A nested count, as in `benchmark ((1000000),1)`.
    if argument.starts_with(b"(") {
        return true;
    }
    let Some(rest) = number(argument).or_else(|| quoted_number(argument)) else {
        return false;
    };
    let count = &argument[..argument.len() - rest.len()];
    let rest = without_space(rest);
    // A computed count, as in `benchmark (1000*1000,1)`.
    let (computed, rest) = match rest.split_first() {
        Some((b'*' | b'+', operand)) => match number(without_space(operand)) {
            Some(after) => (true, without_space(after)),
            None => return without_space(operand).starts_with(b"("),
        },
        _ => (false, rest),
    };
    let Some(expression) = rest.strip_prefix(b",") else {
        return false;
    };
    (computed || is_large(count)) && is_expression(without_space(expression))
}

/// Six or more digits, or an exponent or hexadecimal number.
fn is_large(count: &[u8]) -> bool {
    count.iter().filter(|byte| byte.is_ascii_digit()).count() >= 6
        || count.iter().any(|byte| matches!(byte, b'e' | b'x'))
}

/// A quoted or nested expression, a variable, a function call, or a number
/// that ends the call or is computed with.
fn is_expression(text: &[u8]) -> bool {
    match text.first() {
        Some(b'(' | b'\'' | b'"' | b'@' | b'`') => true,
        Some(byte) if byte.is_ascii_digit() => number(text).is_some_and(|after| {
            without_space(after)
                .first()
                .is_some_and(|byte| matches!(byte, b')' | b'+' | b'-' | b'*' | b'/' | b'%'))
        }),
        _ => calls_a_function(text),
    }
}

/// `md5(`, `md5 (`.
fn calls_a_function(text: &[u8]) -> bool {
    let name = text
        .iter()
        .take_while(|byte| byte.is_ascii_alphanumeric() || **byte == b'_')
        .count();
    name > 0 && without_space(&text[name..]).starts_with(b"(")
}

/// A path as a string, a hexadecimal number, a variable or an expression.
fn file_argument(argument: &[u8]) -> bool {
    matches!(argument.first(), Some(b'\'' | b'"' | b'(' | b'@'))
        || argument.starts_with(b"0x")
        || calls_a_function(argument)
}

/// How a database reads comments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Dialect {
    /// `/* … */` ends at the first `*/`; `#` starts a line comment.
    MySql,
    /// `/* … */` nests, as in SQL Server too; a carriage return also ends a
    /// line comment.
    PostgreSql,
}

/// For each offset of a text, where the whitespace and comments that start
/// there end.
struct Separators(Vec<u32>);

impl Separators {
    /// Fills the table from the end of `text` to its start, one step per byte:
    /// what a comment or a run ends at lies further on and is known already.
    fn of(text: &[u8], dialect: Dialect) -> Self {
        // An offset beyond `u32` cannot occur (the inspected text is bounded
        // far below it) and would read as "no separator".
        let offset = |at: usize| u32::try_from(at).unwrap_or(u32::MAX);
        let mut ends = vec![0; text.len() + 1];
        ends[text.len()] = offset(text.len());
        // Where a comment whose content starts at each offset ends; 0: never.
        let mut comment_ends = vec![0_u32; text.len() + 2];
        let mut line_end = None;
        for at in (0..text.len()).rev() {
            let pair = text.get(at..at + 2);
            let end_after = |start: u32| ends.get(start as usize).copied();
            comment_ends[at] = match pair {
                Some(b"*/") => offset(at + 2),
                Some(b"/*") if dialect == Dialect::PostgreSql => match comment_ends[at + 2] {
                    0 => 0,
                    inner => comment_ends[inner as usize],
                },
                _ => comment_ends[at + 1],
            };
            let byte = text[at];
            let end = if byte.is_ascii_whitespace() || byte == b'\x0b' {
                end_after(offset(at + 1))
            } else if pair == Some(b"/*") {
                Some(comment_ends[at + 2])
                    .filter(|end| *end != 0)
                    .and_then(end_after)
            } else if pair == Some(b"--") || (byte == b'#' && dialect == Dialect::MySql) {
                line_end.and_then(end_after)
            } else {
                None
            };
            ends[at] = end.unwrap_or_else(|| offset(at));
            if byte == b'\n' || (byte == b'\r' && dialect == Dialect::PostgreSql) {
                line_end = Some(offset(at));
            }
        }
        Self(ends)
    }

    /// The offset after the separators at `at`, which is `at` without one.
    fn end(&self, at: usize) -> usize {
        self.0.get(at).map_or(at, |end| *end as usize)
    }
}

#[cfg(test)]
#[path = "calls_tests.rs"]
mod tests;
