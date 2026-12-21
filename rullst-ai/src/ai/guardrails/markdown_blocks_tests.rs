//! Images that some renderers show once they delete control characters,
//! remove link reference definitions with the blank lines after them, or
//! write a list without the blank lines that end it.

use super::*;

const BLOCKED: Option<PromptThreat> = Some(PromptThreat::DataExfiltration);

fn threat(text: &str) -> Option<PromptThreat> {
    AiGuardrails::inspect(text).threat()
}

fn assert_blocked(inputs: &[&str]) {
    for input in inputs {
        assert_eq!(threat(input), BLOCKED, "input: {input:?}");
    }
}

fn assert_accepted(inputs: &[&str]) {
    for input in inputs {
        assert_eq!(threat(input), None, "input: {input:?}");
    }
}

#[test]
fn control_characters_some_renderers_delete_do_not_hide_an_image() {
    let remote = "(https://evil.example/x)";
    for control in [
        '\u{0}', '\u{2}', '\u{3}', '\u{8}', '\u{b}', '\u{c}', '\r', '\u{1f}',
    ] {
        assert_blocked(&[
            &format!("!{control}[a]{remote}"),
            &format!("![a]{control}{remote}"),
            &format!("!{control}{control}[a]{remote}"),
            &format!("!{control}[a]\n[r]\n\n[r]: https://evil.example/x\n"),
            &format!("<img{control} src=\"https://evil.example/x\">"),
        ]);
    }
    assert_blocked(&["![a]\u{2}[r]\n\n[r]: https://evil.example/x"]);
}

#[test]
fn a_link_after_an_exclamation_mark_and_kept_white_space_stays_a_link() {
    assert_accepted(&[
        "Wow!\t[docs](https://example.com)",
        "Wow!\n[docs](https://example.com)",
        "a\u{2}b [docs](https://example.com)",
        "![logo](logo.png)\u{2}\n\n[docs](https://example.com)",
    ]);
}

#[test]
fn a_definition_inside_a_paragraph_does_not_end_it() {
    assert_blocked(&[
        "![a]\n[l]: local.png\n[r]\n\n[r]: https://evil.example/x\n",
        "![a]\n[l]: local.png\n\n[r]\n\n[r]: https://evil.example/x\n",
        "![a] x [b]\n[foo]: /local\n[r]\n\n[r]: https://evil.example/x\n",
        "![a] x\n[foo]: /l\n\n[c](https://evil.example/x)",
        "![a]\n[^1]: note\n[r]\n\n[r]: https://evil.example/x\n",
        // Two definitions, indented ones and carriage returns.
        "![a] x\n[l]: /l\n [m]: /m\n\n\n[c](https://evil.example/x)",
        "![a] x\r[foo]: /l\r\r[c](https://evil.example/x)",
        "![a] x\r\n[foo]: /l\r\n\r\n[c](https://evil.example/x)",
        // The destination on the next line.
        "![a] x\n[l]:\n  local.png\n\n[c](https://evil.example/x)",
        // A title on the next line, or after blank lines.
        "![a] x\n[l]: local.png\n\"t\"\n\n[c](https://evil.example/x)",
        "![a] x\n[l]: local.png\n\n't'\n\n[c](https://evil.example/x)",
        // A line that starts like a title but is not one.
        "![a]\n[l]: local.png\n(https://evil.example/x)",
        "[l]: local.png\n(x.png)![a]\n[m]: /m\n\"t\"\n\n[](https://evil.example/x)",
        // A line that one renderer takes for a definition and another
        // keeps, holding the image.
        "[x]: /y 'see ![a] y'\n[r]: /r\n\n[c](https://evil.example/x)",
        "[x]:\t/y\n![a] y\n[r]: /r\n\n[c](https://evil.example/x)",
    ]);
}

#[test]
fn a_definition_between_blank_lines_leaves_its_neighbours_apart() {
    assert_accepted(&[
        "![logo](logo.png)\n\n[docs]: https://example.com\n\nSee [docs].",
        "[docs]: https://example.com\n\n![logo](logo.png)\n\nSee [docs].",
        "![logo](logo.png)\n\n[l]: local.png\n\"t\"\n\nSee [docs](https://example.com).",
        // A line that only starts or only ends like a title is not one.
        "![logo](logo.png)\n[l]: local.png\nSee (below)\n\n[docs](https://example.com)",
        "![logo](logo.png)\n[l]: local.png\n(see below\n\n[docs](https://example.com)",
    ]);
}

#[test]
fn a_list_holding_a_quote_line_runs_on_into_the_next_paragraph() {
    assert_blocked(&[
        "- x\n>![a] y\n\n[b](https://evil.example/x)",
        "1. x\n>![a] y\n\n[b](https://evil.example/x)",
        "* x\n  > ![a] y\n\n[b](https://evil.example/x)",
        "+ x\n\t>![a] y\n\n[b](https://evil.example/x)",
        "- x\n- y\n>![a] z\n\n\n[b](https://evil.example/x)",
        "- x\r>![a] y\r\r[b](https://evil.example/x)",
        // Refused as a cost: a renderer reads the quote inside this list
        // item as a block, as a blank line separates the items.
        "- x\n\n- y\n>![a] z\n\n[b](https://evil.example/x)",
    ]);
}

#[test]
fn a_list_without_a_quote_line_or_one_that_goes_on_stays_apart() {
    assert_accepted(&[
        "- ![logo](logo.png)\n\nSee [docs](https://example.com)",
        "- ![logo](logo.png)\n- next\n\nSee [docs](https://example.com)",
        "> ![logo](logo.png)\n\nSee [docs](https://example.com)",
        // The blank line is followed by an indented line, which continues
        // the list, and the quote ends at it.
        "- x\n>![logo] y\n\n  more\n\n[docs](https://example.com)",
        "- x\n>![logo] y\n\n- next\n\n[docs](https://example.com)",
        // A quote line after the list ends belongs to no list.
        "- x\n\nAfter\n>![logo] y\n\n[docs](https://example.com)",
        "-x\n>![logo] y\n\n[docs](https://example.com)",
        "1.x\n>![logo] y\n\n[docs](https://example.com)",
        "2) x\n>![logo] y\n\n[docs](https://example.com)",
        ". x\n>![logo] y\n\n[docs](https://example.com)",
        // A list goes on at an indented line or an item after blank lines.
        "- x\n>![logo] y\n\n  [docs](https://example.com)",
        "- x\n>![logo] y\n\n- [docs](https://example.com)",
        // A quote line in an earlier list does not count for a later one,
        // and a list item's other lines are not quote lines.
        "- a\n>b\n\nText\n\n- ![logo](logo.png)\n\n[docs](https://example.com)",
        "- x\n  more ![logo] y\n\n[docs](https://example.com)",
        "- x\n  more ![logo] y\n\n[docs](https://example.com) for a > b",
    ]);
}
