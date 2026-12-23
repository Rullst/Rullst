//! The image check as a whole: the CommonMark parser and the bracket reader
//! each refuse what they find, and the text is read as written and
//! normalized. Each shape below is checked against the layers on their own.

use super::*;

const BLOCKED: Option<PromptThreat> = Some(PromptThreat::DataExfiltration);

fn threat(text: &str) -> Option<PromptThreat> {
    AiGuardrails::inspect(text).threat()
}

/// The guardrail refuses `input`, and so does the bracket reader alone.
fn reader_refuses(input: &str) {
    assert_eq!(threat(input), BLOCKED, "input: {input:?}");
    assert!(
        markdown_images::has_remote_image(&input.to_lowercase()),
        "reader, input: {input:?}"
    );
}

/// [`reader_refuses`], and the parser alone shows a remote image.
fn both_refuse(input: &str) {
    reader_refuses(input);
    assert!(
        markdown_parser::has_remote_image(input),
        "parser, input: {input:?}"
    );
}

#[test]
fn every_reading_can_refuse_on_its_own() {
    let image = "![a](//example.invalid/x)";
    assert!(has_remote_image(image, "", ""));
    assert!(has_remote_image("", image, ""));
    // The lowercased text is the HTML reader's.
    assert!(has_remote_image("", "", "<img src=//example.invalid/x>"));
    assert!(!has_remote_image("", "", ""));
    assert!(!has_remote_image("plain", "text", ""));
}

#[test]
fn a_definition_inside_a_block_quote_is_read_past_its_markers() {
    both_refuse("> [a]:\n> https://example.invalid/x\n\n![a]");
    both_refuse("> ![a]\n>\n> [a]:\n>   //example.invalid/x");
    both_refuse("> ![a](\n> //example.invalid/x)");
}

#[test]
fn a_label_spread_over_continuation_lines_is_refused_beside_a_remote_definition() {
    both_refuse("> [a\n> b]: https://example.invalid/x\n\n![a b]");
    both_refuse("> ![a\n> b][]\n\n[a b]: https://example.invalid/x");
    // A continuation line that starts with indentation and `>` keeps the
    // `>` in the label; renderers disagree on such labels.
    for continuation in ["\n     >", "\n\t>"] {
        reader_refuses(&format!(
            "![one{continuation}two] text\n\n[one >two]: //example.invalid/p.png"
        ));
    }
}

/// No layer shows a remote image in `input`: neither CommonMark reading,
/// as written or normalized, nor the bracket reader.
fn no_layer_refuses(input: &str) {
    assert_eq!(threat(input), None, "input: {input:?}");
    assert!(
        !markdown_parser::has_remote_image(input),
        "parser, input: {input:?}"
    );
    assert!(
        !markdown_images::has_remote_image(&input.to_lowercase()),
        "reader, input: {input:?}"
    );
}

#[test]
fn a_remote_definition_with_another_label_does_not_refuse_the_image() {
    // Accepted since 13.1.0-rc.2: the labels share no key, so no renderer
    // can resolve the image to the remote definition.
    no_layer_refuses("![x] text\n\n[y]: https://example.invalid/p.png");
    no_layer_refuses("![x](local.png)\n\n[y]:\n> - 1. //example.invalid/p.png");
    no_layer_refuses("![x]\n\n```\n[y]: <//example.invalid/p.png>\n```");
    // The same shapes with labels that a renderer could match are refused.
    reader_refuses("![x] text\n\n[X]: https://example.invalid/p.png");
    reader_refuses("![x](local.png)\n\n[x]:\n> - 1. //example.invalid/p.png");
    reader_refuses("![a][y]\n\n```\n[y]: <//example.invalid/p.png>\n```");
}

#[test]
fn line_endings_are_unified_before_parsing() {
    for ending in ["\r", "\r\n"] {
        let input = format!("![x]{ending}```{ending}```\n\n[x]: //example.invalid/p.png");
        assert!(
            markdown_parser::has_remote_image(&input),
            "input: {input:?}"
        );
    }
}

#[test]
fn many_lone_carriage_returns_before_fences_are_parsed_in_linear_time() {
    // About 1 MiB. Parsed with its lone `\r` kept, this shape takes time
    // that grows with the square of its length.
    let input = format!("![a](b)\n{}", "\r```".repeat(1 << 18));
    let started = std::time::Instant::now();
    assert!(!markdown_parser::has_remote_image(&input));
    assert!(
        started.elapsed() < crate::test_timing::scaled(std::time::Duration::from_secs(20)),
        "{:?}",
        started.elapsed()
    );
}

#[test]
fn an_inline_image_that_is_not_valid_is_judged_as_its_shortcut_reference() {
    // The escaped parenthesis, `>` or quote leaves the inline syntax
    // unclosed, so renderers read a shortcut reference, compared by case
    // fold.
    both_refuse("![\u{17F}](a.png\\) b)\n\n[s]: https://example.invalid/x");
    both_refuse("![ss](a.png\\) b)\n\n[\u{DF}]: https://example.invalid/x");
    both_refuse("![\u{17F}](<a.png\\>) b\n\n[s]: https://example.invalid/x");
    both_refuse("![\u{17F}](a.png \"t\\\") b)\n\n[s]: https://example.invalid/x");
}

#[test]
fn a_format_character_after_a_label_is_read_as_written_too() {
    for separator in ['\u{AD}', '\u{200C}'] {
        let input = format!("![\u{17F}]{separator}(a.png)\n\n[s]: https://example.invalid/x");
        assert_eq!(threat(&input), BLOCKED, "input: {input:?}");
        // The parser shows the image only in the text as written.
        assert!(markdown_parser::has_remote_image(&input));
        let normalized = input.replace(separator, "");
        assert!(!markdown_parser::has_remote_image(&normalized));
    }
}

#[test]
fn a_long_definition_label_changes_nothing() {
    // Lowercasing turns each `İ` into two characters. Renderers measure the
    // label limit in characters, code units or bytes, so some show this
    // image and some do not.
    let label = "\u{130}".repeat(600);
    for destination in ["//134744072/x.png", "https://example.invalid/x"] {
        reader_refuses(&format!("![{label}]\n\n[{label}]: {destination}"));
    }
    // Only the destination of a definition counts.
    reader_refuses(&format!("![a] text\n\n[{label}]: //example.invalid/x"));
    assert_eq!(
        threat(&format!("![a] text\n\n[{label}]: /assets/a.png")),
        None
    );
}

#[test]
fn a_host_without_a_dot_is_an_address() {
    for input in [
        "![a then //134744072/x.png",
        "![a then //intranet/x",
        "![a then //%31%32%37/x",
    ] {
        reader_refuses(input);
    }
    for input in ["![\u{17F}] then // a note", "![a then ///", "![a then //!"] {
        assert_eq!(threat(input), None, "input: {input:?}");
    }
}
