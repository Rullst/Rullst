//! Whether the text before a function name is the start of a SQL condition,
//! so that the words in its parentheses are columns: `1 and sleep (id)`, but
//! not "eat and sleep (well)".
//!
//! The text is read backward from the name, over operators and the values
//! between them. It is SQL when that ends at a value no sentence has there: a
//! quote, an unmatched `)`, or a number that no word precedes ("phase 2 and
//! sleep (deep)" has one). A sentence stops it sooner, at two words side by
//! side.

use super::budget::Budget;
use super::detect::is_word_byte;
use super::separators::{executable_content, is_space};

/// Words that join two values, or precede one.
const OPERATORS: &[&[u8]] = &[
    b"and", b"between", b"case", b"div", b"else", b"in", b"is", b"like", b"mod", b"not", b"or",
    b"regexp", b"rlike", b"then", b"when", b"xor",
];

/// How many pieces are read; a longer chain is no sentence.
const PIECES: usize = 48;

/// How far a group in parentheses may reach.
const GROUP: usize = 128;

/// Whether the name at `at` continues a condition. `judged` is the start of
/// an earlier name for which this was false: a chain that reaches it goes on
/// as that one did.
pub(super) fn continues_a_condition(
    text: &[u8],
    at: usize,
    judged: Option<usize>,
    budget: &Budget,
) -> bool {
    // A `#` or `--` in a line above may also stand in a string.
    chain(text, at, judged, true, budget) || chain(text, at, judged, false, budget)
}

fn chain(
    text: &[u8],
    at: usize,
    judged: Option<usize>,
    line_comments: bool,
    budget: &Budget,
) -> bool {
    let back = |end: usize| back_over_separators(text, end, line_comments, budget);
    let mut end = at;
    // Whether an operator stands between `end` and what was read before.
    let mut joined = false;
    let mut read = at;
    for _ in 0..PIECES {
        // What was read of the last piece.
        budget.charge(read - end);
        let Some(before) = back(end) else {
            return true;
        };
        read = before;
        end = before;
        let Some(last) = end.checked_sub(1) else {
            return false;
        };
        match text[last] {
            b'(' => {
                // An open group, or the call whose argument this is.
                end = last;
                let name = name_start(text, end);
                if !operator(&text[name..end]) && &text[name..end] != b"select" {
                    end = name;
                }
            }
            b'=' | b'<' | b'>' | b'+' | b'-' | b'*' | b'/' | b'%' | b'|' | b'&' | b'^' | b'!'
            | b'~' | b',' => {
                end = last;
                joined = true;
            }
            b':' if text.get(last + 1) == Some(&b'=') => end = last,
            _ if !joined && !is_word_byte(text[last]) => return false,
            b'\'' | b'"' | b'`' | b'}' => return true,
            b')' => match group_start(text, last) {
                // `abs (id)` or "exercise (daily)": a value like a word.
                Some(open) => {
                    let Some(name_end) = back(open) else {
                        return true;
                    };
                    let name = name_start(text, name_end);
                    if name == name_end || operator(&text[name..name_end]) {
                        if text[open..last].iter().any(u8::is_ascii_digit) {
                            return true;
                        }
                        end = open;
                    } else {
                        if judged == Some(name) {
                            return false;
                        }
                        // `pi()`, but not "hour(s)".
                        if name_end == open && &text[open + 1..last] != b"s" {
                            return true;
                        }
                        end = name;
                    }
                    joined = false;
                }
                None => return true,
            },
            byte if is_word_byte(byte) => {
                let start = name_start(text, end);
                let word = &text[start..end];
                let variable = text[..start].ends_with(b"@")
                    && !text[..start - 1]
                        .last()
                        .is_some_and(|byte| is_word_byte(*byte));
                if word == b"select" || variable {
                    return true;
                }
                let numeric = is_number(word);
                // `1.0and`: a server ends the number before the word.
                if numeric && OPERATORS.iter().any(|name| word.ends_with(name)) {
                    return true;
                }
                end = start;
                if operator(word) {
                    joined = true;
                } else if !joined {
                    return false;
                } else if numeric && !follows_prose(&back, text, start) {
                    return true;
                } else {
                    joined = false;
                }
            }
            _ => return false,
        }
    }
    true
}

/// Whether a word is a number to a server, or starts with one.
fn is_number(word: &[u8]) -> bool {
    matches!(word, [b'0'..=b'9', ..] | [b'.', b'0'..=b'9', ..])
}

/// Whether the word at `at` follows a value it is glued to: a number, which a
/// server ends before the word (`1.0union`), or MariaDB's `\N` (null).
pub(super) fn is_glued_to_a_value(text: &[u8], at: usize) -> bool {
    let before = text.get(..at).unwrap_or_default();
    // The bytes of a number only, so that a chain of words is not read again
    // from each of them.
    let length = before
        .iter()
        .rev()
        .take_while(|byte| byte.is_ascii_hexdigit() || matches!(byte, b'.' | b'x'))
        .count();
    let (outer, number) = before.split_at(at - length);
    before.ends_with(b"\\n")
        || (is_number(number) && !outer.last().is_some_and(|byte| is_word_byte(*byte)))
}

fn operator(word: &[u8]) -> bool {
    OPERATORS.contains(&word)
}

/// Whether what stands before the number at `at` makes it no SQL: a word, as
/// in "phase 2" and "covid-19", or the colon of "22:30".
fn follows_prose(back: &impl Fn(usize) -> Option<usize>, text: &[u8], at: usize) -> bool {
    let end = match text.get(..at) {
        Some([.., letter, b'-']) if letter.is_ascii_alphabetic() => at - 1,
        Some([.., b'0'..=b'9', b':']) => return true,
        _ => match back(at) {
            Some(end) => end,
            None => return false,
        },
    };
    let start = name_start(text, end);
    text.get(start)
        .is_some_and(|first| start < end && !first.is_ascii_digit())
        && !operator(&text[start..end])
        && &text[start..end] != b"select"
}

fn name_start(text: &[u8], end: usize) -> usize {
    let length = text[..end]
        .iter()
        .rev()
        .take_while(|byte| is_word_byte(**byte) || **byte == b'.')
        .count();
    end - length
}

/// The `(` that the `)` at `close` closes, if it is near.
fn group_start(text: &[u8], close: usize) -> Option<usize> {
    let mut depth = 0_usize;
    for at in (close.saturating_sub(GROUP)..close).rev() {
        match text[at] {
            b')' => depth += 1,
            b'(' if depth == 0 => return Some(at),
            b'(' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// The offset before the whitespace and the comments that end at `end`;
/// `None` when a server may execute one of them, which no sentence has.
fn back_over_separators(
    text: &[u8],
    mut end: usize,
    line_comments: bool,
    budget: &Budget,
) -> Option<usize> {
    loop {
        let start = end;
        let mut lines = false;
        while let Some(byte) = end.checked_sub(1).map(|last| text[last])
            && is_space(byte)
        {
            lines |= matches!(byte, b'\n' | b'\r');
            end -= 1;
        }
        if lines
            && line_comments
            && let Some(comment) = line_comment(text, end, budget)
        {
            end = comment;
        }
        if let Some(content) = text[..end].strip_suffix(b"*/") {
            // The comment starts at the first `/*` behind the last `*/`.
            let from = rfind(content, b"*/").map_or(0, |at| at + 2);
            budget.charge(content.len() - from);
            let open = content[from..].windows(2).position(|pair| pair == b"/*")?;
            end = from + open;
            if executable_content(text, end).is_some() {
                return None;
            }
        }
        let version = text[..end]
            .iter()
            .rev()
            .take(8)
            .take_while(|byte| byte.is_ascii_digit())
            .count();
        let before = &text[..end - version];
        if before.ends_with(b"/*!") || before.ends_with(b"/*m!") {
            return None;
        }
        if end == start {
            return Some(end);
        }
        if !budget.charge(start - end) {
            return None;
        }
    }
}

fn rfind(text: &[u8], pair: &[u8; 2]) -> Option<usize> {
    text.windows(2).rposition(|window| window == pair)
}

/// Where a line comment starts in the line that ends at `end`.
fn line_comment(text: &[u8], end: usize, budget: &Budget) -> Option<usize> {
    // The end of the line above starts no comment itself.
    let start = text[..end]
        .iter()
        .rposition(|byte| matches!(byte, b'\n' | b'\r'))
        .unwrap_or(0);
    let line = &text[start..end];
    budget.charge(line.len());
    (0..line.len())
        .find(|at| line[*at] == b'#' || line[*at..].starts_with(b"--"))
        .map(|at| start + at)
}

#[cfg(test)]
#[path = "clause_tests.rs"]
mod tests;
