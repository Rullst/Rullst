//! A model of showdown 2.1.0 for `run_on_property_tests.rs`, written from
//! its source apart from `markdown_definitions.rs`: the text prepared as
//! `makeHtml` prepares it, `stripLinkDefinitions` (each definition whose
//! label occurs twice is removed, and a title found after blank lines is
//! given back without its delimiters), paragraphs at blank lines with quote
//! markers removed, then in each paragraph code spans and escapes set aside
//! and the image expressions applied in the source's order.
//! Other blocks are read as paragraph text; `data:` definitions are not
//! modelled.

use super::run_on_renderer_models::loads_evil;
use regex::Regex;
use std::collections::HashMap;

/// JavaScript's `\s`, inside a class.
const SPACE: &str = r"\t\n\x0B\x0C\r \u{A0}\u{1680}\u{2000}-\u{200A}\u{2028}\u{2029}\u{202F}\u{205F}\u{3000}\u{FEFF}";

fn is_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

fn is_line_end(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// `makeHtml` up to `stripLinkDefinitions`: escapes, line ends, `&nbsp;`,
/// two line feeds around the text, `detab`, and lines of spaces and tabs
/// emptied (the hashing of code and HTML blocks is not modelled).
fn prepare(text: &str) -> String {
    let text = text.replace('¨', "¨T").replace('$', "¨D");
    let text = text
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\u{a0}', "&nbsp;");
    let text = format!("\n\n{text}\n\n");
    // `detab`, with its sentinels.
    let mut expanded = String::new();
    let characters: Vec<char> = text.chars().collect();
    for (at, c) in characters.iter().enumerate() {
        match c {
            '\t' if characters.get(at + 1) == Some(&'\t') => expanded.push_str("    "),
            '\t' => expanded.push_str("¨A¨B"),
            c => expanded.push(*c),
        }
    }
    let sentinel = Regex::new("¨B([^\n\r\u{2028}\u{2029}]+?)¨A").expect("expression");
    let expanded = sentinel.replace_all(&expanded, |found: &regex::Captures<'_>| {
        let lead = &found[1];
        let units: usize = lead.chars().map(char::len_utf16).sum();
        format!("{lead}{}", " ".repeat(4 - units % 4))
    });
    let expanded = expanded.replace("¨A", "    ").replace("¨B", "");
    let blank = Regex::new(r"(?m)^[ \t]+$").expect("expression");
    // A JavaScript `^` and `$` also stand at U+2028 and U+2029.
    let mut out = String::new();
    for piece in expanded.split_inclusive(['\u{2028}', '\u{2029}']) {
        let end = piece.trim_end_matches(['\u{2028}', '\u{2029}']);
        out.push_str(&blank.replace_all(end, ""));
        out.push_str(&piece[end.len()..]);
    }
    out
}

/// A definition `definition_at` found: its end, label, and the text the
/// source gives back for it when it is used.
struct Definition {
    end: usize,
    label: String,
    destination: String,
    returned: String,
}

/// The source's definition expression at `start`, a line start of `t`, by
/// trying its alternatives in the order a backtracking engine does.
fn definition_at(t: &[char], start: usize) -> Option<Definition> {
    let spaces = t[start..].iter().take(3).take_while(|c| **c == ' ').count();
    let open = start + spaces;
    if t.get(open) != Some(&'[') {
        return None;
    }
    let close = (open + 1..t.len()).find(|at| t[*at] == ']')?;
    if close == open + 1 || t.get(close + 1) != Some(&':') {
        return None;
    }
    let label: String = t[open + 1..close].iter().collect();
    let skip = |mut at: usize| {
        while matches!(t.get(at), Some(' ' | '\t')) {
            at += 1;
        }
        at
    };
    let mut at = skip(close + 2);
    if t.get(at) == Some(&'\n') {
        at = skip(at + 1);
    }
    let angles: Vec<usize> = if t.get(at) == Some(&'<') {
        vec![at + 1, at]
    } else {
        vec![at]
    };
    for from in angles {
        let longest = t[from..]
            .iter()
            .take_while(|c| **c != '>' && !is_space(**c))
            .count();
        for length in (1..=longest).rev() {
            let mut after = from + length;
            if t.get(after) == Some(&'>') {
                after += 1;
            }
            let destination: String = t[from..from + length].iter().collect();
            let mut ends = dimensions(t, after);
            ends.push(after);
            for after in ends {
                if let Some((end, returned)) = tail(t, after) {
                    return Some(Definition {
                        end,
                        label,
                        destination,
                        returned,
                    });
                }
            }
        }
    }
    None
}

/// ` =([*\d]+[A-Za-z%]{0,4})x([*\d]+[A-Za-z%]{0,4})` at `at`: its ends.
fn dimensions(t: &[char], at: usize) -> Vec<usize> {
    let size = |at: usize| -> Vec<usize> {
        let digits = t[at.min(t.len())..]
            .iter()
            .take_while(|c| **c == '*' || c.is_ascii_digit())
            .count();
        let mut ends = Vec::new();
        for d in (1..=digits).rev() {
            let letters = t[at + d..]
                .iter()
                .take(4)
                .take_while(|c| c.is_ascii_alphabetic() || **c == '%')
                .count();
            ends.extend((0..=letters).rev().map(|l| at + d + l));
        }
        ends
    };
    if t.get(at) != Some(&' ') || t.get(at + 1) != Some(&'=') {
        return Vec::new();
    }
    let mut ends = Vec::new();
    for x in size(at + 2) {
        if t.get(x) == Some(&'x') {
            ends.extend(size(x + 1));
        }
    }
    ends
}

/// `[ \t]*\n?[ \t]*(?:(\n*)["|'(](.+?)["|')][ \t]*)?(?:\n+|(?=¨0))` at
/// `at`: the end and what is given back.
fn tail(t: &[char], at: usize) -> Option<(usize, String)> {
    let run = |at: usize| {
        t[at..]
            .iter()
            .take_while(|c| matches!(c, ' ' | '\t'))
            .count()
    };
    let first = run(at);
    for a in (0..=first).rev() {
        let feeds: Vec<bool> = if t.get(at + a) == Some(&'\n') {
            vec![true, false]
        } else {
            vec![false]
        };
        for feed in feeds {
            let b = at + a + usize::from(feed);
            let second = run(b);
            for c in (0..=second).rev() {
                let p = b + c;
                if let Some(found) = title(t, p) {
                    return Some(found);
                }
                if let Some(end) = line_end(t, p) {
                    return Some((end, String::new()));
                }
            }
        }
    }
    None
}

fn title(t: &[char], p: usize) -> Option<(usize, String)> {
    let blank = t[p..].iter().take_while(|c| **c == '\n').count();
    let open = p + blank;
    if !matches!(t.get(open), Some('"' | '|' | '\'' | '(')) {
        return None;
    }
    let mut close = open + 2;
    while close < t.len() && !is_line_end(t[close - 1]) {
        if matches!(t[close], '"' | '|' | '\'' | ')') {
            let after = close
                + 1
                + t[close + 1..]
                    .iter()
                    .take_while(|c| matches!(c, ' ' | '\t'))
                    .count();
            if let Some(end) = line_end(t, after) {
                let returned = if blank > 0 {
                    format!(
                        "{}{}",
                        "\n".repeat(blank),
                        t[open + 1..close].iter().collect::<String>()
                    )
                } else {
                    String::new()
                };
                return Some((end, returned));
            }
        }
        close += 1;
    }
    None
}

/// `(?:\n+|(?=¨0))` at `at`, the sentinel standing at the end.
fn line_end(t: &[char], at: usize) -> Option<usize> {
    let feeds = t[at..].iter().take_while(|c| **c == '\n').count();
    (feeds > 0 || at == t.len()).then_some(at + feeds)
}

/// `stripLinkDefinitions`: the destinations by label and the text.
fn strip_definitions(text: &str) -> (HashMap<String, String>, String) {
    let t: Vec<char> = text.chars().collect();
    let lowercase = text.to_lowercase();
    let mut found = HashMap::new();
    let mut out = String::new();
    let mut at = 0;
    while at < t.len() {
        let line_start = at == 0 || matches!(t[at - 1], '\n' | '\u{2028}' | '\u{2029}');
        if let Some(definition) = line_start.then(|| definition_at(&t, at)).flatten() {
            let label = definition.label.to_lowercase();
            if lowercase.split(label.as_str()).count() > 2 {
                found.insert(label, definition.destination);
                out.push_str(&definition.returned);
            } else {
                out.extend(&t[at..definition.end]);
            }
            at = definition.end;
            continue;
        }
        out.push(t[at]);
        at += 1;
    }
    (found, out)
}

/// Whether showdown shows an image loaded from `evil.example`.
pub(super) fn showdown_shows_remote(text: &str) -> bool {
    let (defined, text) = strip_definitions(&prepare(text));
    let unquote = Regex::new(r"(?m)^[ \t]*>[ \t]?").expect("expression");
    let paragraphs = Regex::new(r"\n[ \t]*\n").expect("expression");
    paragraphs
        .split(&text)
        .any(|paragraph| paragraph_shows_remote(&unquote.replace_all(paragraph, ""), &defined))
}

fn paragraph_shows_remote(text: &str, defined: &HashMap<String, String>) -> bool {
    let text = without_code_spans(text);
    let escapes = Regex::new(r"\\[\\`*_{}\[\]()>#+.!-]").expect("expression");
    let text = escapes.replace_all(&text, "\u{1}").into_owned();
    let not_space = format!("[^{SPACE}]");
    let reference = Regex::new(r"!\[([^\]]*?)\] ?(?:\n *)?\[((?s:.)*?)\]").expect("expression");
    let inline = Regex::new(&format!(
        r#"!\[[^\]]*?\][ \t]*\([ \t]?<?({not_space}+?(?:\({not_space}*?\){not_space}*?)?)>?(?: =[*0-9]+[A-Za-z%]{{0,4}}x[*0-9]+[A-Za-z%]{{0,4}})?[ \t]*(?:"[^"]*?"|'[^"]*?')?[ \t]?\)"#
    ))
    .expect("expression");
    let angled = Regex::new(r#"!\[[^\]]*?\][ \t]*\([ \t]?<([^>]*)>(?: =[*0-9]+[A-Za-z%]{0,4}x[*0-9]+[A-Za-z%]{0,4})?[ \t]*(?:"[^"]*?"|'[^"]*?')?[ \t]?\)"#).expect("expression");
    let shortcut = Regex::new(r"!\[([^\[\]]+)\]").expect("expression");
    let resolve = |alt: &str, id: &str| {
        let id = if id.is_empty() {
            alt.to_lowercase().replace(" \n", " ").replace('\n', " ")
        } else {
            id.to_lowercase()
        };
        defined.get(&id).cloned()
    };
    let mut shown = false;
    let mut step =
        |text: &str, pattern: &Regex, url: &dyn Fn(&regex::Captures<'_>) -> Option<String>| {
            pattern
                .replace_all(text, |found: &regex::Captures<'_>| match url(found) {
                    Some(url) => {
                        shown |= loads_evil(&url.replace("¨D", "$"), true);
                        "\u{1}".to_string()
                    }
                    None => found[0].to_string(),
                })
                .into_owned()
        };
    let text = step(&text, &reference, &|f| resolve(&f[1], &f[2]));
    let text = step(&text, &angled, &|f| Some(f[1].to_string()));
    let text = step(&text, &inline, &|f| Some(f[1].to_string()));
    let _ = step(&text, &shortcut, &|f| resolve(&f[1], ""));
    shown
}

/// `codeSpans`: `(^|[^\\])(`+)([^\r]*?[^`])\2(?!`)`, each span replaced by
/// a placeholder.
fn without_code_spans(text: &str) -> String {
    let t: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut copied = 0;
    let mut floor = 0;
    let mut k = 0;
    while k < t.len() {
        let line_start = k == 0 || t[k - 1] == '\n';
        let after = (line_start && k >= floor) || (k > floor && t[k - 1] != '\\');
        if t[k] != '`' || !after {
            k += 1;
            continue;
        }
        let run = t[k..].iter().take_while(|c| **c == '`').count();
        let close = (1..=run).rev().find_map(|n| {
            (k + n + 1..t.len())
                .find(|j| {
                    t[*j - 1] != '`'
                        && !t[k + n..*j].contains(&'\r')
                        && t[*j..].iter().take_while(|c| **c == '`').count() == n
                })
                .map(|j| j + n)
        });
        match close {
            Some(end) => {
                out.extend(&t[copied..k]);
                out.push('\u{1}');
                copied = end;
                floor = end;
                k = end;
            }
            None => k += 1,
        }
    }
    out.extend(&t[copied..]);
    out
}

#[test]
fn the_model_agrees_with_the_renderer_on_known_texts() {
    // What showdown 2.1.0 shows for each text.
    for (text, shown) in [
        ("![a](https://evil.example/x)", true),
        ("`![a](https://evil.example/x)`", false),
        ("\\![a](https://evil.example/x)", false),
        ("[l]: /u\n\n\"!\"\n[a](https://evil.example/x)", true),
        ("[l]: /u\n\n|!|\n[a](https://evil.example/x)", true),
        ("[l]: /u\n\"!\"\n[a](https://evil.example/x)", false),
        ("![a][r]\n\n[r]: https://evil.example/x", true),
        ("![a][r]\n\n[r]: https://evil.example/x \"t\"", true),
        ("![r]\n\n[r]: https://evil.example/x", true),
        (
            "[zq]: ![a]\n[l]: /l!\n[r]\n\n[r]: https://evil.example/x",
            true,
        ),
        ("> ![a]\n> [r]\n\n[r]: https://evil.example/x", true),
        ("![a]\n\n[r]\n\n[r]: https://evil.example/x", false),
        ("![a](<https://evil.example/x>)", true),
        ("![a]( https://evil.example/x =10x10 \"t\")", true),
    ] {
        assert_eq!(showdown_shows_remote(text), shown, "{text:?}");
    }
}
