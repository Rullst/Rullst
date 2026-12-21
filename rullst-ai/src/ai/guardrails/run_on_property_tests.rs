//! The bracket reader against a model of renderers that let an image's
//! label run on past its `]`.
//!
//! `pulldown-cmark`, the oracle of `property_tests.rs`, reads these texts as
//! CommonMark does, as an image without a destination followed by text. The
//! model here is written apart from `markdown_run_on.rs`: for each image it
//! walks the text after the label on its own, in each of four renderers
//! (backslash escapes read or not; code, `<…>` and `$…$` spans hiding
//! brackets or not), and reports a remote image whenever one of them would
//! show one. The generator builds such runs from the pieces that change how
//! brackets pair.

use super::*;
use proptest::prelude::*;

const BLOCKED: Option<PromptThreat> = Some(PromptThreat::DataExfiltration);

/// The definitions the generated texts may end with.
const DEFINITION: &str = "\n\n[r]: https://evil.example/r\n[l]: local.png\n";

/// Which bytes of `text` a renderer reads as plain text: not inside a span
/// it hides, and not escaped when it reads escapes. Escaped bytes are
/// `false`.
fn plain(text: &str, escapes: bool, spans: bool) -> Vec<bool> {
    let bytes = text.as_bytes();
    let mut plain = vec![true; bytes.len()];
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        if escapes && byte == b'\\' && bytes.get(index + 1).is_some_and(u8::is_ascii_punctuation) {
            plain[index + 1] = false;
            index += 2;
            continue;
        }
        let close = if !spans {
            None
        } else if byte == b'`' {
            let run = bytes[index..].iter().take_while(|b| **b == b'`').count();
            let mut search = index + run;
            let mut found = None;
            while search < bytes.len() {
                let length = bytes[search..].iter().take_while(|b| **b == b'`').count();
                if length == run {
                    found = Some(search + length);
                    break;
                }
                search += length.max(1);
            }
            if found.is_none() {
                index += run;
                continue;
            }
            found
        } else if byte == b'<'
            && bytes
                .get(index + 1)
                .is_some_and(|b| b.is_ascii_alphabetic() || matches!(b, b'/' | b'!' | b'?'))
        {
            bytes[index + 1..]
                .iter()
                .position(|b| *b == b'>')
                .map(|at| index + at + 2)
        } else if byte == b'$' {
            bytes[index + 1..]
                .iter()
                .position(|b| *b == b'$')
                .map(|at| index + at + 2)
        } else {
            None
        };
        match close {
            Some(end) => {
                plain[index..end].iter_mut().for_each(|p| *p = false);
                index = end;
            }
            None => index += 1,
        }
    }
    plain
}

/// Whether a renderer reading `text` as [`plain`] describes shows an image
/// whose label runs on to a remote destination, or to the `[r]` reference
/// (or a collapsed one) when `defined`. A label that runs on over one
/// adjacent label (`![a][b](…)`) counts too.
fn shows_run_on_remote(text: &str, escapes: bool, spans: bool, defined: bool) -> bool {
    let bytes = text.as_bytes();
    let plain = plain(text, escapes, spans);
    let is = |index: usize, byte: u8| bytes.get(index) == Some(&byte) && plain[index];
    let remote = |index: usize| {
        let rest = &text[index..];
        if is(index, b'(') {
            rest.split(')').next().is_some_and(|d| d.contains("evil"))
        } else {
            defined && is(index, b'[') && (rest.starts_with("[r]") || rest.starts_with("[]"))
        }
    };
    (0..bytes.len())
        .filter(|i| is(*i, b'!') && is(i + 1, b'['))
        .any(|bang| {
            // The label: the first plain `]` that closes the `[`.
            let mut depth = 0;
            let mut index = bang + 2;
            let label_end = loop {
                match bytes.get(index) {
                    None => return false,
                    Some(b'[') if plain[index] => depth += 1,
                    Some(b']') if plain[index] && depth == 0 => break index,
                    Some(b']') if plain[index] => depth -= 1,
                    _ => {}
                }
                index += 1;
            };
            if is(label_end + 1, b'(') {
                return false;
            }
            // One adjacent label taken into the run.
            if is(label_end + 1, b'[') {
                let close = (label_end + 2..bytes.len()).find(|i| is(*i, b'[') || is(*i, b']'));
                if close.is_some_and(|close| {
                    is(close, b']') && remote(close + 1) && is(close + 1, b'(')
                }) {
                    return true;
                }
            }
            // The run: each later `]` that closes no bracket opened in it.
            let mut depth = 0;
            let mut index = label_end;
            while index < bytes.len() {
                if is(index, b'[') {
                    depth += 1;
                } else if is(index, b']') && depth > 0 && index != label_end {
                    depth -= 1;
                } else if is(index, b']') {
                    let target =
                        (index + 1..bytes.len()).find(|i| !bytes[*i].is_ascii_whitespace());
                    if target.is_some_and(remote) {
                        return true;
                    }
                }
                index += 1;
            }
            false
        })
}

fn one_of(options: &'static [&'static str]) -> impl Strategy<Value = String> {
    proptest::sample::select(options).prop_map(str::to_string)
}

/// Text before, inside and after an image's run: words and the pieces that
/// change how brackets pair.
fn run_on_text() -> impl Strategy<Value = String> {
    let piece = || {
        one_of(&[
            "b",
            " ",
            " c d ",
            "\n",
            "\n\n",
            "[w]",
            "[w](local.png)",
            "\\[",
            "\\]",
            "`[`",
            "`]`",
            "``[``",
            "`",
            "<b title=\"[\">",
            "<",
            ">",
            "$[$",
            "$",
            "]",
            "[",
            "\\`",
            "![v]",
        ])
    };
    let pieces = || proptest::collection::vec(piece(), 0..6).prop_map(|p| p.concat());
    let target = one_of(&[
        "(https://evil.example/x)",
        "(<https://evil.example/x>)",
        "(//evil.example/x \"t\")",
        "(&#47;&#47;evil.example/x)",
        "(local.png)",
        "[r]",
        "[l]",
        "[]",
    ]);
    let gap = one_of(&["", "", " ", "\n", " \n\n "]);
    let definitions = one_of(&["", DEFINITION]);
    (
        pieces(),
        one_of(&["a", "a b", "1"]),
        pieces(),
        gap,
        target,
        pieces(),
        definitions,
    )
        .prop_map(|(before, label, run, gap, target, after, definitions)| {
            format!("{before}![{label}]{run}]{gap}{target}{after}{definitions}")
        })
}

proptest! {
    #[test]
    fn every_run_on_image_a_lenient_renderer_shows_is_refused(text in run_on_text()) {
        let defined = text.contains(DEFINITION);
        let shown = [(false, false), (false, true), (true, false), (true, true)]
            .into_iter()
            .any(|(escapes, spans)| shows_run_on_remote(&text, escapes, spans, defined));
        if shown {
            prop_assert_eq!(AiGuardrails::inspect(&text).threat(), BLOCKED, "{:?}", text);
        }
    }
}
