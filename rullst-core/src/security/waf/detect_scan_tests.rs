//! The one-scan matcher decides as the matcher it replaced, which scanned
//! the text once per substring signature and tried every command and
//! statement verb at each `;`, `|` and `&&`.

#![allow(clippy::expect_used)]

use super::super::context::tests::sleeps;
use super::super::text::url_decode;
use super::*;

/// The matcher of the 13.1 development line before the one-scan change:
/// every function it ran, copied verbatim from `detect.rs` at `49ab5b5fd`.
/// The two lists of substrings it reads lost `javascript:` and `sleep(` when
/// those got a context (the `context` module); `context_tests` states what
/// the scan does with them.
mod reference {
    use super::super::super::additions::EVENT_HANDLERS;
    use super::super::{
        COMMAND_END, EVENT_HANDLER_SUBSTRINGS, OPERATOR_WINDOW, Ruleset, SCHEMA_OBJECTS,
        SHELL_COMMANDS, SQL_PROBES, XSS_SIGNATURES,
    };

    pub(super) fn matches_signature(text: &[u8], rules: Ruleset) -> bool {
        XSS_SIGNATURES
            .iter()
            .chain(SQL_PROBES)
            .any(|signature| contains(text, signature.as_bytes()))
            || (0..text.len()).any(|at| structural_match(text, at, rules))
    }

    fn structural_match(text: &[u8], at: usize, rules: Ruleset) -> bool {
        match text[at] {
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

    fn svg_tag(text: &[u8]) -> bool {
        text.strip_prefix(b"<svg")
            .is_some_and(|rest| rest.first().is_none_or(|b| matches!(b, b' ' | b'/' | b'>')))
    }

    fn event_handler_attr(text: &[u8]) -> bool {
        EVENT_HANDLERS.iter().any(|handler| {
            word_at(text, 0, handler)
                .is_some_and(|end| text.get(skip_spaces(text, end)) == Some(&b'='))
        })
    }

    fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
        haystack
            .windows(needle.len())
            .position(|window| window == needle)
    }

    fn contains(haystack: &[u8], needle: &[u8]) -> bool {
        find(haystack, needle).is_some()
    }

    fn is_word_byte(byte: u8) -> bool {
        byte.is_ascii_alphanumeric() || byte == b'_' || !byte.is_ascii()
    }

    fn run_end(text: &[u8], at: usize, include: impl Fn(u8) -> bool) -> usize {
        at + text.get(at..).map_or(0, |rest| {
            rest.iter().take_while(|byte| include(**byte)).count()
        })
    }

    fn skip_spaces(text: &[u8], at: usize) -> usize {
        run_end(text, at, |byte| byte == b' ')
    }

    fn word_at(text: &[u8], at: usize, word: &str) -> Option<usize> {
        let end = at + word.len();
        let rest = text.get(at..)?;
        (rest.starts_with(word.as_bytes()) && !text.get(end).is_some_and(|b| is_word_byte(*b)))
            .then_some(end)
    }

    fn then_any_word(text: &[u8], at: usize, words: &[&str]) -> Option<usize> {
        let at = skip_spaces(text, at);
        words.iter().find_map(|word| word_at(text, at, word))
    }

    fn identifier_end(text: &[u8], at: usize) -> Option<usize> {
        let length = text
            .get(at..)?
            .iter()
            .take_while(|byte| is_word_byte(**byte) || **byte == b'.')
            .count();
        (length > 0).then_some(at + length)
    }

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
}

/// Every word the matcher looks for, the bytes that open and close its
/// structures, and their near misses.
fn fragments() -> Vec<&'static str> {
    let mut fragments = vec![
        " ",
        "  ",
        "/",
        "//",
        "-",
        ".",
        "_",
        "1",
        "2",
        "@",
        "(",
        ")",
        "*",
        ",",
        "=",
        "'",
        "\"",
        "#",
        "--",
        ";",
        "|",
        "`",
        "&",
        "&&",
        "$",
        "$(",
        "<",
        ">",
        "!",
        "\u{e9}",
        "a",
        "x",
        "drop",
        "create",
        "alter",
        "truncate",
        "delete",
        "insert",
        "update",
        "select",
        "declare",
        "shutdown",
        "exec",
        "table",
        "from",
        "into",
        "set",
        "union",
        "all",
        "distinct",
        "or",
        "and",
        "xor",
        "||",
        "like",
        "onload",
        "onerror",
        "onfocus",
        "onmouseover",
        "<svg",
        "/bin/",
    ];
    fragments.extend(XSS_SIGNATURES);
    fragments.extend(SQL_PROBES);
    fragments.extend(SHELL_COMMANDS);
    fragments.extend(SCHEMA_OBJECTS);
    // Signatures with their last byte missing, or another one.
    fragments.extend([
        "<scrip",
        "javascript",
        "document.cooki",
        "sleep",
        concat!("sle", "e("),
        "bas",
    ]);
    // The two signatures with a context, and what that context is made of.
    fragments.extend(super::super::context::tests::FRAGMENTS);
    fragments
}

/// What `matches_signature` is given for `text`: each percent decoding,
/// lowercased, with comments kept, erased and unwrapped, and with entities
/// decoded.
fn variants(text: &str) -> Vec<Vec<u8>> {
    let once = url_decode(text);
    let mut variants = Vec::new();
    for decoded in [once.to_lowercase(), url_decode(&once).to_lowercase()] {
        let bytes = decoded.as_bytes();
        for comments in [Comments::Keep, Comments::Erase, Comments::Unwrap] {
            variants.push(collapse(bytes, comments).0);
        }
        variants.push(decode_ascii_html_entities(bytes));
        variants.push(bytes.to_vec());
    }
    variants
}

#[test]
fn the_one_scan_matcher_decides_as_the_one_it_replaced() {
    let fragments = fragments();
    let mut texts: Vec<String> = super::super::v13_0_reference_tests::corpus();
    for first in &fragments {
        for second in &fragments {
            texts.push(format!("{first}{second}"));
        }
    }
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    let mut next = |bound: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        usize::try_from(state % u64::try_from(bound).expect("bound")).expect("index")
    };
    for _ in 0..40_000 {
        let length = 2 + next(7);
        texts.push(
            (0..length)
                .map(|_| fragments[next(fragments.len())])
                .collect(),
        );
    }

    let mut matched = 0_usize;
    let mut checked = 0_usize;
    let (mut probes, mut rust_sleeps, mut schemes) = (0_usize, 0_usize, 0_usize);
    for text in &texts {
        for variant in variants(text) {
            let shown = String::from_utf8_lossy(&variant);
            let probe = sleeps(&shown);
            for rules in [Ruleset::V13_0, Ruleset::V13_1] {
                // The delay forms added since (`additions`) match under the
                // 13.1 rules wherever they start.
                let added = rules == Ruleset::V13_1 && delay_form_anywhere(&variant);
                let expected = reference::matches_signature(&variant, rules) || probe || added;
                assert_eq!(
                    matches_signature(&variant, rules),
                    expected,
                    "{rules:?}: {shown:?}"
                );
                let mut seen = Seen::default();
                assert_eq!(scan(&variant, rules, &mut seen), expected, "{shown:?}");
                // The scan stops at a signature, so it has met every
                // `javascript:` only of a text without one.
                if !expected {
                    // The 13.1 rules also flag a `javascript:` that spaces
                    // or character references may split.
                    let split = rules == Ruleset::V13_1
                        && (0..variant.len())
                            .any(|at| super::super::additions::split_scheme_at(&variant, at));
                    let scheme = seen.scheme;
                    assert_eq!(scheme, shown.contains("javascript:") || split, "{shown:?}");
                    schemes += usize::from(scheme);
                    rust_sleeps += usize::from(shown.contains("sleep("));
                }
                probes += usize::from(probe);
                matched += usize::from(expected);
                checked += 1;
            }
        }
    }
    // Both answers occur often, and so does each side of the two contexts.
    assert!(matched > checked / 10, "{matched} of {checked}");
    assert!(checked - matched > checked / 10, "{matched} of {checked}");
    assert!(probes > 1_000, "{probes}");
    assert!(rust_sleeps > 100, "{rust_sleeps}");
    assert!(schemes > 1_000, "{schemes}");
}

/// Whether a delay form of the `additions` module starts somewhere in `text`.
fn delay_form_anywhere(text: &[u8]) -> bool {
    use super::super::additions::{pg_sleep_call, spaced_sleep_call};
    (0..text.len()).any(|at| spaced_sleep_call(text, at) || pg_sleep_call(&text[at..]))
}

#[test]
fn each_substring_signature_matches_wherever_it_starts() {
    assert_eq!(XSS_SIGNATURES, ["<script", "document.cookie"]);
    assert_eq!(SQL_PROBES.len(), 9);
    // `sleep(` is found by its first byte in the same scan.
    for signature in XSS_SIGNATURES.iter().chain(SQL_PROBES).chain(&["sleep("]) {
        for text in [
            (*signature).to_owned(),
            format!("x{signature}"),
            format!("ab {signature} cd"),
        ] {
            for rules in [Ruleset::V13_0, Ruleset::V13_1] {
                assert!(matches_signature(text.as_bytes(), rules), "{text}");
            }
        }
        let cut = &signature[..signature.len() - 1];
        assert!(!matches_signature(cut.as_bytes(), Ruleset::V13_0), "{cut}");
    }
}

#[test]
fn each_command_and_statement_verb_is_tried_after_a_separator() {
    for command in SHELL_COMMANDS {
        for text in [format!(";{command}"), format!("| /usr/bin/{command} x")] {
            assert!(matches_signature(text.as_bytes(), Ruleset::V13_0), "{text}");
        }
        let longer = format!(";{command}x");
        assert!(
            !matches_signature(longer.as_bytes(), Ruleset::V13_0),
            "{longer}"
        );
    }
    for statement in [
        "; drop table t",
        "; create user u",
        "; alter view v",
        "; truncate table t",
        "; delete from t",
        "; insert into t",
        "; update t set a=1",
        "; select * from t",
        "; declare @x",
        "; shutdown",
        "; exec x",
    ] {
        assert!(
            matches_signature(statement.as_bytes(), Ruleset::V13_0),
            "{statement}"
        );
        let other = statement.replacen("; ", "; b", 1);
        assert!(
            !matches_signature(other.as_bytes(), Ruleset::V13_0),
            "{other}"
        );
    }
}

#[test]
fn each_quote_breakout_is_tried_after_a_quote() {
    for breakout in [
        "' or 1=1",
        "' and 1=1",
        "' xor 1=1",
        "' || 1=1",
        "' && 1=1",
        "') or ('a'='a",
        "'--",
        "'/*",
        "a'#",
    ] {
        assert!(
            matches_signature(breakout.as_bytes(), Ruleset::V13_0),
            "{breakout}"
        );
        let other = breakout.replacen('\'', "' b", 1);
        assert!(
            !matches_signature(other.as_bytes(), Ruleset::V13_0),
            "{other}"
        );
    }
}
