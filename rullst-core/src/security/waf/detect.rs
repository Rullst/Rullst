//! Structural injection signatures for the Core WAF.
//!
//! The text is percent-decoded and lowercased by the caller. Every check runs
//! on that text with whitespace runs collapsed to one space, and again with
//! each closed SQL comment (`/* … */`) replaced by a space. A keyword alone
//! never matches: SQL keywords need injection syntax around them and a command
//! name needs a preceding shell metacharacter, so "please select an option" or
//! "curl the API" pass while `1 union select …` and `; curl http://x` do not.
//! The text is scanned once. What the 13.1 rules read on from a place in it is
//! paid from the budget of the `budget` module.
//!
//! That is what 13.0.0 checked, and it runs under every [`Ruleset`], except
//! that since 13.1.0 `javascript:` and `sleep(` each have one context in
//! which they are no signature (the `context` module). Under
//! [`Ruleset::V13_1`] the text is also checked with the content of MySQL
//! executable comments (`/*!50000 … */`) kept in place of the comment, and,
//! when one appears, after decoding HTML character references of printable
//! ASCII and whitespace; `<svg`, four event-handler attributes followed by
//! optional spaces and `=`, and forms of the script scheme that 13.0.0 never
//! matched (the `additions` module) are signatures as well, and so are
//! function calls and word pairs whose parts whitespace, comments or quotes
//! keep apart (the `calls` and `pairs` modules), `union` glued to a number and
//! more statements (the `statements` module). These additions refuse text
//! 13.0.0 accepted, which is why `[app] behavior` selects them.

use std::cell::Cell;

use super::Ruleset;
use super::additions::{event_handler_attr, script_scheme, split_scheme_at, svg_tag};
use super::budget::Budget;
use super::calls::{needs_a_look, refused};
use super::clause::is_glued_to_a_value;
use super::collapse::{Comments, collapse, contains, needs_whitespace_collapse};
use super::commands::runs_command;
use super::context::{script_scheme_at, sleep_probe};
use super::entities::{Whitespace, decode_ascii_html_entities, has_reference};
use super::first_byte::{FirstByteIndex, PrefixIndex};
use super::forms::forms_of;
use super::pairs::{may_be_split, may_start_statement, meets_comment};
use super::parts::Sql;

/// The signatures matched as substrings: of cross-site scripting, then the
/// functions, objects and clauses that only SQL injection probes use. So are
/// `javascript:`, where [`has_script_scheme`](super::context::has_script_scheme)
/// finds it, and `sleep(`, except before a Rust `Duration` ([`sleep_probe`]).
const SUBSTRINGS: &[&str] = &[
    "<script",
    "document.cookie",
    "benchmark(",
    "waitfor delay",
    "pg_sleep(",
    "information_schema",
    "@@version",
    "xp_cmdshell",
    "load_file(",
    "into outfile",
    "into dumpfile",
];

/// The event-handler signatures of 13.0.0, matched anywhere in the text,
/// inside a word too, and only without a space before `=`. The structural
/// scan finds them at their `o`, which saves two substring scans.
const EVENT_HANDLER_SUBSTRINGS: &[&[u8]] = &[b"onload=", b"onerror="];

/// Objects a chained `drop`, `create` or `alter` statement names.
pub(super) const SCHEMA_OBJECTS: &[&str] = &[
    "table",
    "database",
    "schema",
    "view",
    "index",
    "user",
    "procedure",
    "function",
    "trigger",
];

/// How many bytes after a quote-breaking `or`/`and` may hold a comparison.
const OPERATOR_WINDOW: usize = 32;

/// Whether `bytes` contains `/*` so comment stripping could expose a split
/// signature.
#[cfg_attr(mutants, mutants::skip)]
fn may_contain_sql_comment(bytes: &[u8]) -> bool {
    contains(bytes, b"/*")
}

/// Whether the decoded, lowercased `text` carries an injection signature
/// of `rules`.
pub(super) fn is_injection(text: &str, rules: Ruleset, budget: &Budget) -> bool {
    let bytes = text.as_bytes();
    let collapsed: std::borrow::Cow<'_, [u8]> = if needs_whitespace_collapse(bytes, rules) {
        std::borrow::Cow::Owned(collapse(bytes, Comments::Keep, rules).0)
    } else {
        std::borrow::Cow::Borrowed(bytes)
    };
    // This scan meets every `javascript:` of `text` and of the texts below;
    // its context is read in `text`, where a line break is not yet a space.
    // So is what separates a function name from its parenthesis.
    let mut seen = Seen::new(budget);
    if scan(&collapsed, rules, &mut seen) || seen.confirmed_in(bytes, rules) {
        return true;
    }
    if may_contain_sql_comment(bytes) {
        // As 13.0.0: every closed comment separates what surrounds it, an
        // executable one included (`union/*!99999 x*/select`).
        let (erased, executable_comment) = collapse(bytes, Comments::Erase, rules);
        if erased.as_slice() != collapsed.as_ref() && matches_signature(&erased, rules) {
            return true;
        }
        // MySQL runs what an executable comment holds.
        // The calls and pairs in one were judged above, read both ways.
        if executable_comment
            && rules.adds_13_1()
            && matches_signature(&collapse(bytes, Comments::Unwrap, rules).0, rules)
        {
            return true;
        }
    }
    if rules.adds_13_1() && has_reference(bytes) {
        let collapsed = |text: &[u8]| collapse(text, Comments::Keep, rules).0;
        let decoded = decode_ascii_html_entities(bytes, Whitespace::Decode);
        let mut seen = Seen::new(budget);
        if decoded.as_slice() != bytes
            && (scan(&collapsed(&decoded), rules, &mut seen) || seen.confirmed_in(&decoded, rules))
        {
            return true;
        }
        // As 13.1.0-rc.1: the `;` of a `&tab;` may start a statement.
        let kept = decode_ascii_html_entities(bytes, Whitespace::Keep);
        let mut seen = Seen::without_forms(budget);
        return kept != decoded
            && (scan(&collapsed(&kept), rules, &mut seen)
                || (seen.scheme && script_scheme(&kept, rules)));
    }
    false
}

/// What a [`scan`] met that only the text before collapsing can confirm.
struct Seen<'a> {
    budget: &'a Budget,
    /// `javascript:`, or one that spaces or references may split.
    scheme: bool,
    /// The name of a function that a probe calls, and what may be its call.
    function: bool,
    /// The first word of a pair of the `pairs` module and a comment.
    pair: bool,
    /// Whether the forms of the `statements` module were judged in the text
    /// with its comments, as each server reads them.
    forms_judged: bool,
}

impl<'a> Seen<'a> {
    fn new(budget: &'a Budget) -> Self {
        Self {
            budget,
            scheme: false,
            function: false,
            pair: false,
            forms_judged: false,
        }
    }

    /// For a text whose statement forms are judged in another reading.
    fn without_forms(budget: &'a Budget) -> Self {
        Self {
            forms_judged: true,
            ..Self::new(budget)
        }
    }

    fn confirmed_in(&self, text: &[u8], rules: Ruleset) -> bool {
        (self.scheme && script_scheme(text, rules)) || self.calls_in(text)
    }

    fn calls_in(&self, text: &[u8]) -> bool {
        (self.function || self.pair) && refused(text, self.pair, self.budget)
    }

    /// Records whether the 13.1 rules judge what stands at `at` in the text
    /// before collapsing. One find is enough: the look is at the whole text.
    fn note_function<const ADDED: bool>(&mut self, text: &[u8], at: usize) {
        self.function = self.function || (ADDED && needs_a_look(text, at));
    }

    /// As [`Self::note_function`], for a pair of words.
    fn note_pair<const ADDED: bool>(&mut self, text: &[u8], at: usize) {
        self.pair = self.pair || (ADDED && may_be_split(text, at));
    }
}

/// [`scan`] of a text whose `javascript:` and statement forms are judged in
/// another one, the same with its comments.
fn matches_signature(text: &[u8], rules: Ruleset) -> bool {
    scan(text, rules, &mut Seen::without_forms(&Budget::of(0)))
}

/// One scan of `text`: at each offset, the substring signatures and the
/// structures that start there. Records in `seen` what needs another look.
fn scan(text: &[u8], rules: Ruleset, seen: &mut Seen<'_>) -> bool {
    // A scan of its own for each, so that 13.0 pays nothing for 13.1.
    match rules {
        Ruleset::V13_0 => scan_with::<false>(text, seen),
        Ruleset::V13_1 => scan_with::<true>(text, seen),
    }
}

/// [`scan`], with the rules added in 13.1.0 if `ADDED`. Nothing that it finds
/// is one byte long, so the last one starts nothing.
fn scan_with<const ADDED: bool>(text: &[u8], seen: &mut Seen<'_>) -> bool {
    let index = if ADDED {
        &PREFIXES_13_1
    } else {
        &PREFIXES_13_0
    };
    text.windows(2).enumerate().any(|(at, bytes)| {
        index.holds(bytes[0], bytes[1])
            && (substring_at(text, at) || structural_match::<ADDED>(text, at, seen))
    })
}

/// Whether one of [`SUBSTRINGS`] starts at `at`; the byte there selects the
/// only ones that can.
fn substring_at(text: &[u8], at: usize) -> bool {
    let rest = &text[at..];
    SUBSTRING_INDEX
        .starting_with(text[at])
        .any(|signature| rest.starts_with(signature.as_bytes()))
}

static SUBSTRING_INDEX: FirstByteIndex = FirstByteIndex::of(SUBSTRINGS);

/// How the structures of [`structural_match`] start. The scan never reaches an
/// arm without its prefix here.
const STRUCTURES: &[&str] = &["j", "sl", "un", "on", "'", "\"", ";", "|", "`", "&&", "$("];

/// The same for the arms of the rules added in 13.1.0.
const ADDED_STRUCTURES: &[&str] = &["pg", "be", "lo", "u&", "in", "wa", "<s"];

/// The places at which a [`scan`] looks further.
static PREFIXES_13_0: PrefixIndex = PrefixIndex::of(&[SUBSTRINGS, STRUCTURES]);
static PREFIXES_13_1: PrefixIndex = PrefixIndex::of(&[SUBSTRINGS, STRUCTURES, ADDED_STRUCTURES]);

/// The first bytes of what [`quote_breaks_out`] recognises after a quote:
/// `--`, `/*`, `#`, `or`, `and`, `xor`, `||` and `&&`.
const QUOTE_BREAKOUT_STARTS: &[u8] = b"-/#aox|&";

/// Whether `byte` starts a statement that [`chains_statement`] recognises.
pub(super) const fn starts_verb(byte: u8) -> bool {
    matches!(
        byte,
        b'a' | b'c' | b'd' | b'e' | b'i' | b'm' | b'r' | b's' | b't' | b'u' | b'v' | b'w'
    )
}

/// Checks the structures that start at `at`. What only the text before
/// collapsing can confirm is recorded in `seen`: `javascript:` and, under the
/// 13.1 rules, one that spaces or character references may split
/// ([`split_scheme_at`]) and what the `calls` and `pairs` modules judge.
fn structural_match<const ADDED: bool>(text: &[u8], at: usize, seen: &mut Seen<'_>) -> bool {
    match (text[at], text.get(at + 1)) {
        (b'j', _) => {
            seen.scheme |= script_scheme_at(text, at) || (ADDED && split_scheme_at(text, at));
            false
        }
        (b's', Some(b'l')) => {
            seen.note_function::<ADDED>(text, at);
            sleep_probe(&text[at..])
        }
        (b'p', Some(b'g')) | (b'b', Some(b'e')) | (b'l', Some(b'o')) | (b'u', Some(b'&')) => {
            seen.note_function::<ADDED>(text, at);
            false
        }
        (b'i', Some(b'n')) | (b'w', Some(b'a')) => {
            seen.note_pair::<ADDED>(text, at);
            false
        }
        (b'\'' | b'"', _) => quote_breaks_out(text, at),
        (b';', _) => {
            // Most of a crafted flood ends at this first look.
            (may_start_statement(&text[at + 1..]) && {
                seen.note_pair::<ADDED>(text, at);
                chains_statement::<ADDED>(text, at + 1, seen)
            }) || runs_command(text, at + 1)
        }
        (b'|' | b'`', _) => runs_command(text, at + 1),
        (b'&', Some(b'&')) => runs_command(text, at + 2),
        (b'$', Some(b'(')) => runs_command(text, at + 2),
        (b'u', Some(b'n')) => {
            seen.note_pair::<ADDED>(text, at);
            unions_select(&text[at..])
                && (at == 0
                    || !is_word_byte(text[at - 1])
                    || (ADDED && is_glued_to_a_value(text, at)))
        }
        (b'o', Some(b'n')) => {
            let rest = &text[at..];
            EVENT_HANDLER_SUBSTRINGS
                .iter()
                .any(|signature| rest.starts_with(signature))
                || (ADDED && (at == 0 || !is_word_byte(text[at - 1])) && event_handler_attr(rest))
        }
        (b'<', _) if ADDED => svg_tag(&text[at..]),
        _ => false,
    }
}

/// Identifier bytes; non-ASCII bytes count so accented words stay whole.
pub(super) fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || !byte.is_ascii()
}

/// The offset after the run of bytes from `at` that `include` accepts.
pub(super) fn run_end(text: &[u8], at: usize, include: impl Fn(u8) -> bool) -> usize {
    at + text.get(at..).map_or(0, |rest| {
        rest.iter().take_while(|byte| include(**byte)).count()
    })
}

pub(super) fn skip_spaces(text: &[u8], at: usize) -> usize {
    run_end(text, at, |byte| byte == b' ')
}

/// The offset after `word` when `text[at..]` starts with it as a whole word.
pub(super) fn word_at(text: &[u8], at: usize, word: &str) -> Option<usize> {
    let end = at + word.len();
    let rest = text.get(at..)?;
    // The first byte rules out most words without comparing the rest.
    (rest.first() == word.as_bytes().first()
        && rest.starts_with(word.as_bytes())
        && !text.get(end).is_some_and(|b| is_word_byte(*b)))
    .then_some(end)
}

/// The offset after the next word when, after optional spaces, it is one of `words`.
fn then_any_word(text: &[u8], at: usize, words: &[&str]) -> Option<usize> {
    let at = skip_spaces(text, at);
    words.iter().find_map(|word| word_at(text, at, word))
}

/// The offset after an identifier (letters, digits, `_` and `.`) at `at`.
fn identifier_end(text: &[u8], at: usize) -> Option<usize> {
    let end = run_end(text, at, |byte| is_word_byte(byte) || byte == b'.');
    (end > at).then_some(end)
}

/// `' or '1'='1`, `" or ""="`, `admin'--`, `admin'#`: a quote followed by a
/// boolean operator and a comparison, or by a SQL comment.
fn quote_breaks_out(text: &[u8], quote: usize) -> bool {
    let at = run_end(text, quote + 1, |byte| matches!(byte, b' ' | b')'));
    let rest = &text[at.min(text.len())..];
    if !rest
        .first()
        .is_some_and(|byte| QUOTE_BREAKOUT_STARTS.contains(byte))
    {
        return false;
    }
    if rest.starts_with(b"--") || rest.starts_with(b"/*") {
        return true;
    }
    if rest.starts_with(b"#") {
        // `#` opens a MySQL comment; `"#fff"` or `'#1'` open a value instead.
        return quote > 0 && is_word_byte(text[quote - 1]);
    }
    let operator = then_any_word(text, at, &["or", "and", "xor"])
        .or_else(|| (rest.starts_with(b"||") || rest.starts_with(b"&&")).then_some(at + 2));
    operator.is_some_and(|end| {
        let window = &text[end..text.len().min(end + OPERATOR_WINDOW)];
        window.iter().enumerate().any(|(at, byte)| match byte {
            b'=' | b'<' | b'>' | b'#' => true,
            b'-' => window.get(at + 1) == Some(&b'-'),
            b'l' => window[at..].starts_with(b"like"),
            _ => false,
        })
    })
}

/// The longest statement verb, and one byte to see that it ends there.
const VERB_WINDOW: usize = 9;

/// The word at `at` if a statement verb may be that long, and its end.
pub(super) fn verb_at(text: &[u8], at: usize) -> (&[u8], usize) {
    let rest = text.get(at..).unwrap_or_default();
    let length = rest
        .iter()
        .take(VERB_WINDOW)
        .take_while(|byte| is_word_byte(**byte))
        .count();
    (rest.get(..length).unwrap_or_default(), at + length)
}

/// `; drop table`, `; delete from`, `; select * …`: a second statement after
/// a `;`, recognised by its verb and the clause that must follow it.
/// Under the 13.1 rules the forms of the `statements` module count too, and
/// `seen` records whether a comment stands where one of them goes on.
fn chains_statement<const ADDED: bool>(text: &[u8], at: usize, seen: &mut Seen<'_>) -> bool {
    let at = skip_spaces(text, at);
    // The 13.1 rules read a query in parentheses; it has no verb for 13.0.
    if !text
        .get(at)
        .is_some_and(|byte| starts_verb(*byte) || *byte == b'(')
    {
        return false;
    }
    let (verb, end) = verb_at(text, at);
    let recognised = match verb {
        b"drop" | b"create" | b"alter" => then_any_word(text, end, SCHEMA_OBJECTS).is_some(),
        b"truncate" => then_any_word(text, end, &["table"]).is_some(),
        b"delete" => then_any_word(text, end, &["from"]).is_some(),
        b"insert" => then_any_word(text, end, &["into"]).is_some(),
        b"update" => identifier_end(text, skip_spaces(text, end))
            .and_then(|table| then_any_word(text, table, &["set"]))
            .is_some(),
        b"select" => selects_columns(text, skip_spaces(text, end)),
        b"declare" => text.get(skip_spaces(text, end)) == Some(&b'@'),
        b"shutdown" | b"exec" => true,
        _ => false,
    };
    if recognised || seen.forms_judged || !ADDED {
        return recognised;
    }
    // A verb without a form, unless it is behind a parenthesis.
    if !verb.is_empty() && forms_of(verb).is_empty() {
        return false;
    }
    let comment = Cell::new(false);
    let skip = |at: usize| {
        let end = skip_spaces(text, at);
        comment.set(comment.get() || meets_comment(text, end));
        end
    };
    let found = Sql::new(text, &skip, seen.budget).starts_statement(at);
    seen.pair |= comment.get();
    found || seen.budget.is_spent()
}

/// `select *`, `select 1`, `select @@…` or `select a, b from`.
fn selects_columns(text: &[u8], at: usize) -> bool {
    match text.get(at) {
        Some(b'*' | b'@' | b'(' | b'\'' | b'"') => return true,
        Some(byte) if byte.is_ascii_digit() => return true,
        _ => {}
    }
    let Some(mut end) = identifier_end(text, at) else {
        return false;
    };
    loop {
        let next = skip_spaces(text, end);
        if text.get(next) != Some(&b',') {
            break;
        }
        match identifier_end(text, skip_spaces(text, next + 1)) {
            Some(column) => end = column,
            None => return false,
        }
    }
    then_any_word(text, end, &["from"]).is_some()
}

/// `union select`, `union all select`, `union (select`.
fn unions_select(text: &[u8]) -> bool {
    let Some(mut at) = word_at(text, 0, "union") else {
        return false;
    };
    let skip_open = |at: usize| run_end(text, at, |byte| matches!(byte, b' ' | b'('));
    at = skip_open(at);
    if let Some(end) = word_at(text, at, "all").or_else(|| word_at(text, at, "distinct")) {
        at = skip_open(end);
    }
    word_at(text, at, "select").is_some()
}

#[cfg(test)]
#[path = "detect_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "detect_scan_tests.rs"]
mod scan_tests;
