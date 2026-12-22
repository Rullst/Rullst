//! Structural injection signatures for the Core WAF.
//!
//! The text is percent-decoded and lowercased by the caller. Every check runs
//! on that text with whitespace runs collapsed to one space, and again with
//! each closed SQL comment (`/* … */`) replaced by a space. A keyword alone
//! never matches: SQL keywords need injection syntax around them and a command
//! name needs a preceding shell metacharacter, so "please select an option" or
//! "curl the API" pass while `1 union select …` and `; curl http://x` do not.
//! Every check scans the text once with bounded look-ahead.
//!
//! That is what 13.0.0 checked, and it runs under every [`Ruleset`], except
//! that since 13.1.0 `javascript:` and `sleep(` each have one context in
//! which they are no signature (the `context` module). Under
//! [`Ruleset::V13_1`] the text is also checked with the content of MySQL
//! executable comments (`/*!50000 … */`) kept in place of the comment, and,
//! when `&#` appears, after decoding numeric HTML character references of
//! printable ASCII; `<svg`, four event-handler attributes followed by
//! optional spaces and `=`, and forms of the delay and script-scheme
//! signatures that 13.0.0 never matched (the `additions` module) are
//! signatures as well. These additions refuse
//! text 13.0.0 accepted, which is why `[app] behavior` selects them.

use super::Ruleset;
use super::additions::{
    event_handler_attr, pg_sleep_call, script_scheme, spaced_sleep_call, split_scheme_at, svg_tag,
};
use super::calls::{names_a_function, split_call};
use super::context::{script_scheme_at, sleep_probe};
use super::entities::decode_ascii_html_entities;
use super::first_byte::FirstByteIndex;

/// Cross-site scripting signatures, matched as substrings. `javascript:` is
/// one too, where [`has_script_scheme`](super::context::has_script_scheme)
/// finds it.
const XSS_SIGNATURES: &[&str] = &["<script", "document.cookie"];

/// The event-handler signatures of 13.0.0, matched anywhere in the text,
/// inside a word too, and only without a space before `=`. The structural
/// scan finds them at their `o`, which saves two substring scans.
const EVENT_HANDLER_SUBSTRINGS: &[&[u8]] = &[b"onload=", b"onerror="];

/// Functions, objects and clauses that only SQL injection probes use.
/// `sleep(` is one too, except before a Rust `Duration` ([`sleep_probe`]).
const SQL_PROBES: &[&str] = &[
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

/// Commands an injected shell fragment typically runs.
const SHELL_COMMANDS: &[&str] = &[
    "sh",
    "bash",
    "zsh",
    "cat",
    "ls",
    "id",
    "whoami",
    "curl",
    "wget",
    "nc",
    "ncat",
    "ping",
    "rm",
    "python",
    "perl",
    "php",
    "powershell",
    "cmd",
];

/// Bytes that may end a command name: the end of a shell word.
const COMMAND_END: &[u8] = b" ;|&`)<>$'\"";

/// Objects a chained `drop`, `create` or `alter` statement names.
const SCHEMA_OBJECTS: &[&str] = &[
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

/// Whether collapsing whitespace in `bytes` would change anything (either a
/// non-space ASCII whitespace byte or two consecutive spaces).
#[cfg_attr(mutants, mutants::skip)]
fn needs_whitespace_collapse(bytes: &[u8]) -> bool {
    let mut prev_space = false;
    for &byte in bytes {
        if byte == b' ' {
            if prev_space {
                return true;
            }
            prev_space = true;
        } else if byte.is_ascii_whitespace() {
            return true;
        } else {
            prev_space = false;
        }
    }
    false
}

/// Whether `bytes` contains `/*` so comment stripping could expose a split
/// signature.
#[cfg_attr(mutants, mutants::skip)]
fn may_contain_sql_comment(bytes: &[u8]) -> bool {
    contains(bytes, b"/*")
}

/// Whether the decoded, lowercased `text` carries an injection signature
/// of `rules`.
pub(super) fn is_injection(text: &str, rules: Ruleset) -> bool {
    let bytes = text.as_bytes();
    let collapsed: std::borrow::Cow<'_, [u8]> = if needs_whitespace_collapse(bytes) {
        std::borrow::Cow::Owned(collapse(bytes, Comments::Keep).0)
    } else {
        std::borrow::Cow::Borrowed(bytes)
    };
    // This scan meets every `javascript:` of `text` and of the texts below;
    // its context is read in `text`, where a line break is not yet a space.
    // So is what separates a function name from its parenthesis.
    let mut seen = Seen::default();
    if scan(&collapsed, rules, &mut seen) || seen.confirmed_in(bytes, rules) {
        return true;
    }
    if may_contain_sql_comment(bytes) {
        // As 13.0.0: every closed comment separates what surrounds it, an
        // executable one included (`union/*!99999 x*/select`).
        let (erased, executable_comment) = collapse(bytes, Comments::Erase);
        if erased.as_slice() != collapsed.as_ref() && matches_signature(&erased, rules) {
            return true;
        }
        // MySQL runs what an executable comment holds.
        if executable_comment
            && rules.adds_13_1()
            && matches_signature(&collapse(bytes, Comments::Unwrap).0, rules)
        {
            return true;
        }
    }
    if rules.adds_13_1() && contains(bytes, b"&#") {
        let decoded = decode_ascii_html_entities(bytes);
        let mut seen = Seen::default();
        if decoded.as_slice() != bytes
            && (scan(&collapse(&decoded, Comments::Keep).0, rules, &mut seen)
                || seen.confirmed_in(&decoded, rules))
        {
            return true;
        }
    }
    // Databases separate words with a vertical tab too, which ASCII
    // whitespace in Rust does not include. The copy has none.
    rules.adds_13_1() && text.contains(VERTICAL_TAB) && is_injection(&spaced(text), rules)
}

const VERTICAL_TAB: char = '\u{b}';

fn spaced(text: &str) -> String {
    text.replace(VERTICAL_TAB, " ")
}

/// What a [`scan`] met that only the text before collapsing can confirm.
#[derive(Default)]
struct Seen {
    /// `javascript:`, or one that spaces or references may split.
    scheme: bool,
    /// The name of a function that a probe calls.
    function: bool,
}

impl Seen {
    fn confirmed_in(&self, text: &[u8], rules: Ruleset) -> bool {
        (self.scheme && script_scheme(text, rules)) || (self.function && split_call(text))
    }
}

/// [`scan`] of a text whose `javascript:` is judged in another one.
fn matches_signature(text: &[u8], rules: Ruleset) -> bool {
    scan(text, rules, &mut Seen::default())
}

/// One scan of `text`: at each offset, the substring signatures and the
/// structures that start there. Records in `seen` what needs another look.
fn scan(text: &[u8], rules: Ruleset, seen: &mut Seen) -> bool {
    (0..text.len()).any(|at| substring_at(text, at) || structural_match(text, at, rules, seen))
}

/// Whether one of [`XSS_SIGNATURES`] or [`SQL_PROBES`] starts at `at`; the
/// byte there selects the only ones that can.
fn substring_at(text: &[u8], at: usize) -> bool {
    let rest = &text[at..];
    [&XSS_INDEX, &SQL_PROBE_INDEX].into_iter().any(|index| {
        index
            .starting_with(text[at])
            .any(|signature| rest.starts_with(signature.as_bytes()))
    })
}

static XSS_INDEX: FirstByteIndex = FirstByteIndex::of(XSS_SIGNATURES);
static SQL_PROBE_INDEX: FirstByteIndex = FirstByteIndex::of(SQL_PROBES);
static SHELL_COMMAND_INDEX: FirstByteIndex = FirstByteIndex::of(SHELL_COMMANDS);

/// The first bytes of what [`quote_breaks_out`] recognises after a quote:
/// `--`, `/*`, `#`, `or`, `and`, `xor`, `||` and `&&`.
const QUOTE_BREAKOUT_STARTS: &[u8] = b"-/#aox|&";

/// The first bytes of the statements [`chains_statement`] recognises.
const STATEMENT_VERB_STARTS: &[u8] = b"acdeistu";

/// Checks the structures that start at `at`. What only the text before
/// collapsing can confirm is recorded in `seen`: `javascript:` and, under the
/// 13.1 rules, one that spaces or character references may split
/// ([`split_scheme_at`]) and the function names of the `calls` module.
fn structural_match(text: &[u8], at: usize, rules: Ruleset, seen: &mut Seen) -> bool {
    if rules.adds_13_1() && matches!(text[at], b's' | b'p' | b'b' | b'l') {
        seen.function |= names_a_function(text, at);
    }
    match text[at] {
        b'j' => {
            seen.scheme |=
                script_scheme_at(text, at) || (rules.adds_13_1() && split_scheme_at(text, at));
            false
        }
        b's' => sleep_probe(&text[at..]) || (rules.adds_13_1() && spaced_sleep_call(text, at)),
        b'p' if rules.adds_13_1() => pg_sleep_call(&text[at..]),
        b'\'' | b'"' => quote_breaks_out(text, at),
        b';' => chains_statement(text, at + 1) || runs_command(text, at + 1),
        b'|' | b'`' => runs_command(text, at + 1),
        b'&' if text.get(at + 1) == Some(&b'&') => runs_command(text, at + 2),
        b'$' if text.get(at + 1) == Some(&b'(') => runs_command(text, at + 2),
        b'u' => (at == 0 || !is_word_byte(text[at - 1])) && unions_select(&text[at..]),
        b'o' => {
            let rest = &text[at..];
            EVENT_HANDLER_SUBSTRINGS
                .iter()
                .any(|signature| rest.starts_with(signature))
                || (rules.adds_13_1()
                    && (at == 0 || !is_word_byte(text[at - 1]))
                    && event_handler_attr(rest))
        }
        b'<' if rules.adds_13_1() => svg_tag(&text[at..]),
        _ => false,
    }
}

/// What [`collapse`] does with a closed SQL comment (`/* … */`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Comments {
    /// Comments stay as written.
    Keep,
    /// Each comment becomes one space, as in 13.0.0.
    Erase,
    /// As [`Comments::Erase`], except that a MySQL executable comment
    /// (`/*!50000 … */`) becomes its content without the version digits,
    /// between spaces, so a payload inside it stays visible.
    Unwrap,
}

/// Collapses ASCII whitespace runs to one space and treats each closed
/// `/* … */` comment as `comments` says. Also returns whether a closed
/// comment was an executable one (`/*!`), when comments are not kept. Each
/// step consumes input, so the output never exceeds the input.
fn collapse(text: &[u8], comments: Comments) -> (Vec<u8>, bool) {
    let mut out = Vec::with_capacity(text.len());
    let mut unclosed_comment = false;
    let mut executable_comment = false;
    let mut rest = text;
    while let [byte, tail @ ..] = rest {
        if comments != Comments::Keep
            && !unclosed_comment
            && let Some(comment) = rest.strip_prefix(b"/*")
        {
            match find(comment, b"*/") {
                Some(end) => {
                    push_space(&mut out);
                    if let Some(after_bang) = comment[..end].strip_prefix(b"!") {
                        executable_comment = true;
                        if comments == Comments::Unwrap {
                            let version_digits = after_bang
                                .iter()
                                .take_while(|byte| byte.is_ascii_digit())
                                .count();
                            for &inner in &after_bang[version_digits..] {
                                if inner.is_ascii_whitespace() {
                                    push_space(&mut out);
                                } else {
                                    out.push(inner);
                                }
                            }
                            push_space(&mut out);
                        }
                    }
                    rest = comment.get(end + 2..).unwrap_or_default();
                    continue;
                }
                // No later comment can close either: stop searching.
                None => unclosed_comment = true,
            }
        }
        if byte.is_ascii_whitespace() {
            push_space(&mut out);
        } else {
            out.push(*byte);
        }
        rest = tail;
    }
    (out, executable_comment)
}

fn push_space(out: &mut Vec<u8>) {
    if out.last() != Some(&b' ') {
        out.push(b' ');
    }
}

/// The offset of the first `needle` in `haystack`. The needle's length is a
/// constant, so each window is compared in place rather than by a call.
fn find<const N: usize>(haystack: &[u8], needle: &[u8; N]) -> Option<usize> {
    haystack
        .windows(N)
        .position(|window| window == needle.as_slice())
}

fn contains<const N: usize>(haystack: &[u8], needle: &[u8; N]) -> bool {
    find(haystack, needle).is_some()
}

/// Identifier bytes; non-ASCII bytes count so accented words stay whole.
fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || !byte.is_ascii()
}

/// The offset after the run of bytes from `at` that `include` accepts.
fn run_end(text: &[u8], at: usize, include: impl Fn(u8) -> bool) -> usize {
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
    let length = text
        .get(at..)?
        .iter()
        .take_while(|byte| is_word_byte(**byte) || **byte == b'.')
        .count();
    (length > 0).then_some(at + length)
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
        window
            .iter()
            .any(|byte| matches!(byte, b'=' | b'<' | b'>' | b'#'))
            || contains(window, b"--")
            || contains(window, b"like")
    })
}

/// `; drop table`, `; delete from`, `; select * …`: a second statement after
/// a `;`, recognised by its verb and the clause that must follow it.
fn chains_statement(text: &[u8], at: usize) -> bool {
    let at = skip_spaces(text, at);
    if !text
        .get(at)
        .is_some_and(|byte| STATEMENT_VERB_STARTS.contains(byte))
    {
        return false;
    }
    let verb = |word| word_at(text, at, word);
    if let Some(end) = verb("drop")
        .or_else(|| verb("create"))
        .or_else(|| verb("alter"))
    {
        return then_any_word(text, end, SCHEMA_OBJECTS).is_some();
    }
    if let Some(end) = verb("truncate") {
        return then_any_word(text, end, &["table"]).is_some();
    }
    if let Some(end) = verb("delete") {
        return then_any_word(text, end, &["from"]).is_some();
    }
    if let Some(end) = verb("insert") {
        return then_any_word(text, end, &["into"]).is_some();
    }
    if let Some(end) = verb("update") {
        return identifier_end(text, skip_spaces(text, end))
            .and_then(|table| then_any_word(text, table, &["set"]))
            .is_some();
    }
    if let Some(end) = verb("select") {
        return selects_columns(text, skip_spaces(text, end));
    }
    if let Some(end) = verb("declare") {
        return text.get(skip_spaces(text, end)) == Some(&b'@');
    }
    verb("shutdown").is_some() || verb("exec").is_some()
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

/// A command name, optionally behind a path such as `/bin/`, starting at
/// `at` after a shell metacharacter.
fn runs_command(text: &[u8], at: usize) -> bool {
    let start = skip_spaces(text, at);
    let Some(token) = text.get(start..) else {
        return false;
    };
    let token_length = token
        .iter()
        .take_while(|byte| is_word_byte(**byte) || matches!(byte, b'/' | b'.' | b'-'))
        .count();
    let name = token[..token_length]
        .iter()
        .rposition(|byte| *byte == b'/')
        .map_or(start, |slash| start + slash + 1);
    let Some(&first) = text.get(name) else {
        return false;
    };
    SHELL_COMMAND_INDEX.starting_with(first).any(|command| {
        if !text[name..].starts_with(command.as_bytes()) {
            return false;
        }
        let end = run_end(text, name + command.len(), |byte| byte.is_ascii_digit());
        text.get(end).is_none_or(|byte| COMMAND_END.contains(byte))
    })
}

#[cfg(test)]
#[path = "detect_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "detect_scan_tests.rs"]
mod scan_tests;
