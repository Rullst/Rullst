//! The word pairs of the signatures (`union select`, `; drop table`) with a
//! comment between the words that the detector does not erase: a line comment
//! or a comment inside a comment. For
//! [`Ruleset::V13_1`](super::Ruleset::V13_1) only.
//!
//! Without a comment the detector's own scan judges the pair, so a comment is
//! required here.

use super::detect::{
    SCHEMA_OBJECTS, STATEMENT_VERB_STARTS, is_word_byte, run_end, skip_spaces, word_at,
};
use super::separators::Run;

/// Whether a comment follows the first word of a pair, or a `;` or the verb
/// behind it, at `at` in the collapsed text: the cheap test in the detector's
/// one scan, without which [`pair_at`] finds nothing.
pub(super) fn may_be_split(text: &[u8], at: usize) -> bool {
    let comment = |at: usize| {
        matches!(
            text.get(skip_spaces(text, at)..),
            Some([b'/', b'*', ..] | [b'-', b'-', ..] | [b'#', ..])
        )
    };
    if !first_word(text, at) {
        return false;
    }
    let letters = |at: usize| run_end(text, at, |byte| byte.is_ascii_lowercase());
    match text[at] {
        b';' => {
            let verb = skip_spaces(text, at + 1);
            let end = letters(verb);
            // The name after `update` stands between two gaps.
            comment(at + 1) || comment(end) || word_at(text, verb, "update").is_some()
        }
        b'u' => {
            let open = |at: usize| run_end(text, at, |byte| matches!(byte, b' ' | b'('));
            let next = open(at + "union".len());
            comment(next) || comment(open(letters(next)))
        }
        _ => comment(letters(at)),
    }
}

/// Whether the first word of a pair, or the `;` before a statement, stands at
/// `at`.
pub(super) fn first_word(text: &[u8], at: usize) -> bool {
    match text.get(at) {
        Some(b';') => true,
        Some(b'u') => starts_word(text, at) && word_at(text, at, "union").is_some(),
        Some(b'i') => starts_word(text, at) && word_at(text, at, "into").is_some(),
        Some(b'w') => word_at(text, at, "waitfor").is_some(),
        _ => false,
    }
}

/// Whether a pair with a comment inside starts at `at`. `run` finds the
/// separators at an offset.
pub(super) fn pair_at(text: &[u8], run: &impl Fn(usize) -> Run, at: usize) -> bool {
    if !first_word(text, at) {
        return false;
    }
    let then = |first: &str, seconds: &[&str]| {
        let gap = run(at + first.len());
        gap.comment && any_word(text, gap.end(), seconds).is_some()
    };
    match text[at] {
        b';' => statement(text, run, at + 1),
        b'u' => union_select(text, run, at + "union".len()),
        b'i' => then("into", &["outfile", "dumpfile"]),
        _ => then("waitfor", &["delay", "time"]),
    }
}

fn starts_word(text: &[u8], at: usize) -> bool {
    !at.checked_sub(1)
        .and_then(|before| text.get(before))
        .is_some_and(|byte| is_word_byte(*byte))
}

fn any_word(text: &[u8], at: usize, words: &[&str]) -> Option<usize> {
    words.iter().find_map(|word| word_at(text, at, word))
}

/// How many separators and parentheses may stand between `union` and
/// `select`; more is no prose either.
const UNION_STEPS: usize = 64;

/// `union`, then `all` or `distinct` or neither, then `select`, with
/// separators and opening parentheses between them.
fn union_select(text: &[u8], run: &impl Fn(usize) -> Run, mut at: usize) -> bool {
    let mut comment = false;
    let mut quantified = false;
    for _ in 0..UNION_STEPS {
        let gap = run(at);
        comment |= gap.comment;
        at = gap.end();
        if text.get(at) == Some(&b'(') {
            at += 1;
        } else if let Some(end) = any_word(text, at, &["all", "distinct"])
            && !quantified
        {
            (at, quantified) = (end, true);
        } else {
            return comment && word_at(text, at, "select").is_some();
        }
    }
    comment
}

/// The longest table name read after `update`.
const NAME_WINDOW: usize = 128;

/// A second statement behind the `;` before `at`: its verb and what must
/// follow it, with a comment before or after the verb.
fn statement(text: &[u8], run: &impl Fn(usize) -> Run, at: usize) -> bool {
    let before = run(at);
    let at = before.end();
    if !text
        .get(at)
        .is_some_and(|byte| STATEMENT_VERB_STARTS.contains(byte))
    {
        return false;
    }
    let after = |verb: &str| {
        word_at(text, at, verb)
            .map(run)
            .map(|gap| (gap.end(), before.comment || gap.comment))
    };
    let split = |verb: &str| after(verb).filter(|(_, comment)| *comment);
    let then = |verb: &str, seconds: &[&str]| {
        split(verb).is_some_and(|(at, _)| any_word(text, at, seconds).is_some())
    };
    ["drop", "create", "alter"]
        .iter()
        .any(|verb| then(verb, SCHEMA_OBJECTS))
        || then("truncate", &["table"])
        || then("delete", &["from"])
        || then("insert", &["into"])
        || split("declare").is_some_and(|(at, _)| text.get(at) == Some(&b'@'))
        || split("select").is_some_and(|(at, _)| {
            text.get(at)
                .is_some_and(|byte| b"*@('\"0123456789".contains(byte))
        })
        || after("update").is_some_and(|(at, comment)| {
            let name = text
                .iter()
                .skip(at)
                .take(NAME_WINDOW)
                .take_while(|byte| is_word_byte(**byte) || **byte == b'.')
                .count();
            let gap = run(at + name);
            name > 0 && (comment || gap.comment) && word_at(text, gap.end(), "set").is_some()
        })
}

#[cfg(test)]
#[path = "pairs_tests.rs"]
mod tests;
