//! Structural injection signatures for the Core WAF.
//!
//! The text is percent-decoded (up to two bounded passes) and lowercased by
//! the caller. Every check runs on that text with whitespace runs collapsed to
//! one space, again with each closed SQL comment (`/* … */`) replaced by a
//! space (while unwrapping MySQL executable comments `/*!50000 … */` so
//! payloads inside them stay visible), and—only when `&#` appears—once more
//! after decoding printable ASCII numeric HTML entities. A keyword alone
//! never matches: SQL keywords need injection syntax around them and a command
//! name needs a preceding shell metacharacter, so "please select an option" or
//! "curl the API" pass while `1 union select …` and `; curl http://x` do not.
//! Every check scans the text once with bounded look-ahead.

/// Cross-site scripting signatures, matched as substrings.
const XSS_SIGNATURES: &[&str] = &["<script", "javascript:", "document.cookie"];

/// Inline HTML event handler attributes matched with optional spaces before `=`.
const EVENT_HANDLERS: &[&str] = &["onload", "onerror", "onfocus", "onmouseover"];

/// Functions, objects and clauses that only SQL injection probes use.
const SQL_PROBES: &[&str] = &[
    "sleep(",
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

/// Whether the decoded, lowercased `text` carries an injection signature.
pub(super) fn is_injection(text: &str) -> bool {
    let bytes = text.as_bytes();
    let collapsed: std::borrow::Cow<'_, [u8]> = if needs_whitespace_collapse(bytes) {
        std::borrow::Cow::Owned(collapse(bytes, false))
    } else {
        std::borrow::Cow::Borrowed(bytes)
    };
    if matches_signature(&collapsed) {
        return true;
    }
    if may_contain_sql_comment(bytes) {
        let stripped = collapse(bytes, true);
        if stripped.as_slice() != collapsed.as_ref() && matches_signature(&stripped) {
            return true;
        }
    }
    if contains(bytes, b"&#") {
        let decoded = decode_ascii_html_entities(bytes);
        if decoded.as_slice() != bytes && matches_signature(&collapse(&decoded, false)) {
            return true;
        }
    }
    false
}

fn matches_signature(text: &[u8]) -> bool {
    XSS_SIGNATURES
        .iter()
        .chain(SQL_PROBES)
        .any(|signature| contains(text, signature.as_bytes()))
        || (0..text.len()).any(|at| structural_match(text, at))
}

/// Checks the structures that start at `at`.
fn structural_match(text: &[u8], at: usize) -> bool {
    match text[at] {
        b'\'' | b'"' => quote_breaks_out(text, at),
        b';' => chains_statement(text, at + 1) || runs_command(text, at + 1),
        b'|' | b'`' => runs_command(text, at + 1),
        b'&' if text.get(at + 1) == Some(&b'&') => runs_command(text, at + 2),
        b'$' if text.get(at + 1) == Some(&b'(') => runs_command(text, at + 2),
        b'<' => svg_tag(&text[at..]),
        b'o' => (at == 0 || !is_word_byte(text[at - 1])) && event_handler_attr(&text[at..]),
        b'u' => (at == 0 || !is_word_byte(text[at - 1])) && unions_select(&text[at..]),
        _ => false,
    }
}

/// `<svg>`, `<svg ...>`, `<svg/...>` without flagging prose identifiers like `<svgicon>`.
fn svg_tag(text: &[u8]) -> bool {
    text.strip_prefix(b"<svg")
        .is_some_and(|rest| rest.first().is_none_or(|b| matches!(b, b' ' | b'/' | b'>')))
}

/// `onload=`, `onerror =`, `onfocus =`, `onmouseover =`.
fn event_handler_attr(text: &[u8]) -> bool {
    EVENT_HANDLERS.iter().any(|handler| {
        word_at(text, 0, handler).is_some_and(|end| text.get(skip_spaces(text, end)) == Some(&b'='))
    })
}

/// Decodes printable ASCII numeric HTML character references (`&#106;`, `&#x6a;`)
/// into their lowercase ASCII bytes so entity-obfuscated XSS probes stay visible.
fn decode_ascii_html_entities(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if let Some((decoded, consumed)) = parse_ascii_entity(&bytes[i..]) {
            out.push(decoded);
            i += consumed;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    out
}

/// Maximum digit count parsed in an ASCII numeric HTML entity (`&#00000106;`).
const MAX_ENTITY_DIGITS: usize = 8;

fn parse_ascii_entity(rest: &[u8]) -> Option<(u8, usize)> {
    let after_prefix = rest.strip_prefix(b"&#")?;
    let (radix, digits_start) = if after_prefix.first() == Some(&b'x') {
        (16_u32, 3_usize)
    } else {
        (10_u32, 2_usize)
    };
    let tail = rest.get(digits_start..)?;
    let digit_count = tail
        .iter()
        .take(MAX_ENTITY_DIGITS)
        .take_while(|byte| {
            if radix == 16 {
                byte.is_ascii_hexdigit()
            } else {
                byte.is_ascii_digit()
            }
        })
        .count();
    let semi_at = digits_start + digit_count;
    if rest.get(semi_at) != Some(&b';') {
        return None;
    }
    let digits = std::str::from_utf8(&rest[digits_start..semi_at]).ok()?;
    let code_point = u32::from_str_radix(digits, radix).ok()?;
    if !(0x20..=0x7e).contains(&code_point) {
        return None;
    }
    Some(((code_point as u8).to_ascii_lowercase(), semi_at + 1))
}

/// Collapses ASCII whitespace runs to one space and, when `strip_comments` is
/// set, replaces each closed `/* … */` comment with a space while unwrapping
/// MySQL executable comments (`/*!50000 … */`) so payloads inside them remain
/// visible. Each step consumes input, so the output never exceeds the input.
fn collapse(text: &[u8], strip_comments: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut unclosed_comment = false;
    let mut rest = text;
    while let [byte, tail @ ..] = rest {
        if strip_comments
            && !unclosed_comment
            && let Some(comment) = rest.strip_prefix(b"/*")
        {
            match find(comment, b"*/") {
                Some(end) => {
                    push_space(&mut out);
                    if let Some(after_bang) = comment[..end].strip_prefix(b"!") {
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
    out
}

fn push_space(out: &mut Vec<u8>) {
    if out.last() != Some(&b' ') {
        out.push(b' ');
    }
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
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

fn skip_spaces(text: &[u8], at: usize) -> usize {
    run_end(text, at, |byte| byte == b' ')
}

/// The offset after `word` when `text[at..]` starts with it as a whole word.
fn word_at(text: &[u8], at: usize, word: &str) -> Option<usize> {
    let end = at + word.len();
    let rest = text.get(at..)?;
    (rest.starts_with(word.as_bytes()) && !text.get(end).is_some_and(|b| is_word_byte(*b)))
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
    SHELL_COMMANDS.iter().any(|command| {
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
