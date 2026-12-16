//! The one-scan matcher decides as the matcher it replaced, which scanned
//! the text once per substring signature and tried every command and
//! statement verb at each `;`, `|` and `&&` (SEC-CS-05).

#![allow(clippy::expect_used)]

use super::super::text::url_decode;
use super::*;

/// The matcher of the 13.1 development line before the one-scan change,
/// copied verbatim except for its substring search (the `contains` of
/// that line, inlined); its helpers are the current ones.
mod reference {
    use super::super::*;

    pub(super) fn matches_signature(text: &[u8], rules: Ruleset) -> bool {
        XSS_SIGNATURES.iter().chain(SQL_PROBES).any(|signature| {
            text.windows(signature.len())
                .any(|window| window == signature.as_bytes())
        }) || (0..text.len()).any(|at| structural_match(text, at, rules))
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
        "slee(",
        "bas",
    ]);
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
    for text in &texts {
        for variant in variants(text) {
            for rules in [Ruleset::V13_0, Ruleset::V13_1] {
                let expected = reference::matches_signature(&variant, rules);
                assert_eq!(
                    matches_signature(&variant, rules),
                    expected,
                    "{rules:?}: {:?}",
                    String::from_utf8_lossy(&variant)
                );
                matched += usize::from(expected);
                checked += 1;
            }
        }
    }
    // Both answers occur often.
    assert!(matched > checked / 10, "{matched} of {checked}");
    assert!(checked - matched > checked / 10, "{matched} of {checked}");
}

#[test]
fn each_substring_signature_matches_wherever_it_starts() {
    for signature in XSS_SIGNATURES.iter().chain(SQL_PROBES) {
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
