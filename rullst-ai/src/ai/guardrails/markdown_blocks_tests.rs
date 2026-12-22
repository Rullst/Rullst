//! Images that some renderers show once they delete control characters,
//! remove link reference definitions with the blank lines after them (and
//! give back a title that was not one), or write a list without the blank
//! lines between its items and after it.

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
        // The blank lines between items go too, also before an item's
        // first paragraph, and a quote may follow the marker.
        "- x\n> q\n- ![a] y\n\n- z\n\n[b](https://evil.example/x)",
        "* \n>![]\n* \n\n x\n\n[][r]\n[r]:http://evil.example",
        "- > q\n\t- t\n \n \n- ![a] y\n\nx [b](https://evil.example/x)",
        // Refused as a cost: a renderer reads the quote inside these list
        // items as a block, as a blank line separates the items.
        "- x\n\n- y\n>![a] z\n\n[b](https://evil.example/x)",
        "- x\n>![a] y\n\n- next\n\n[b](https://evil.example/x)",
        "- x\n>![a] y\n\n- [b](https://evil.example/x)",
    ]);
}

#[test]
fn a_list_without_a_quote_line_or_one_that_goes_on_stays_apart() {
    assert_accepted(&[
        "- ![logo](logo.png)\n\nSee [docs](https://example.com)",
        "- ![logo](logo.png)\n- next\n\nSee [docs](https://example.com)",
        "> ![logo](logo.png)\n\nSee [docs](https://example.com)",
        // The blank line is followed by an indented line, a second
        // paragraph of the item, and the quote ends at it.
        "- x\n>![logo] y\n\n  more\n\n[docs](https://example.com)",
        "- x\n> q\n- ![logo] y\n\n  more [docs](https://example.com)",
        // A quote line after the list ends belongs to no list.
        "- x\n\nAfter\n>![logo] y\n\n[docs](https://example.com)",
        "-x\n>![logo] y\n\n[docs](https://example.com)",
        "1.x\n>![logo] y\n\n[docs](https://example.com)",
        "2) x\n>![logo] y\n\n[docs](https://example.com)",
        ". x\n>![logo] y\n\n[docs](https://example.com)",
        // A list goes on at an indented line after blank lines.
        "- x\n>![logo] y\n\n  [docs](https://example.com)",
        // A quote line in an earlier list does not count for a later one,
        // and a list item's other lines are not quote lines.
        "- a\n>b\n\nText\n\n- ![logo](logo.png)\n\n[docs](https://example.com)",
        "- x\n  more ![logo] y\n\n[docs](https://example.com)",
        "- x\n  more ![logo] y\n\n[docs](https://example.com) for a > b",
    ]);
}

#[test]
fn a_title_given_back_on_its_own_line_joins_the_next_line() {
    assert_blocked(&[
        "[l]: /u\n\n\"!\"\n[a](https://evil.example/x)",
        "[l]: /u\n\n\"![a]\"\n[r]\n\n[r]: https://evil.example/x",
        "[l]: /u\n\n(![a])\n(https://evil.example/x)",
        "[l]: /u\n\n|!|\n[a](https://evil.example/x)",
        "[l]: /u\n\n'!'\n\n\n[a](https://evil.example/x)",
    ]);
    assert_accepted(&[
        // A title on the definition's line or the next is no text.
        "[l]: /u\n\"Wow!\"\n[docs](https://example.com)",
        "[l]: /u \"Wow!\"\n[docs](https://example.com)",
        // Without blank lines before it, or a definition, a line in
        // quotes stays where it is.
        "Read this\n\n\"Wow!\"\n[docs](https://example.com)",
        "[l]: /u\n\n\"Wow\"\n[docs](https://example.com)",
        "[l]: /u\n\n\"!\" x\n[docs](https://example.com)",
    ]);
}

#[test]
fn a_definition_shaped_line_a_renderer_keeps_keeps_its_text() {
    assert_blocked(&[
        "![a]\n[l]: /local\n|t|\n[r]\n\n[r]: https://evil.example/x",
        "[x]: y ![a]\n[l]: /local\n[r]\n\n[r]: https://evil.example/x",
        "[]: ![a]\n[l]: /local\n[r]\n\n[r]: https://evil.example/x",
        "![a]\n[l]: /local\n[r]: x y\n\n[r]: https://evil.example/x",
        // An unused definition holding the image stays; a used one goes.
        "[zq]: ![a]\n[l]: /local!\n[r]\n\n[r]: https://evil.example/x",
        // A definition a removal makes is removed in turn.
        "![a] x\n[l]:\n[m]: /u\nw\n\n[c](https://evil.example/x)",
        // Abbreviations and empty labels inside a list item.
        "- ![a]\n*[html]: x\n[r] y\n\n[r]: https://evil.example/x",
        "- ![a]\n[]: /local\n[r] y\n\n[r]: https://evil.example/x",
    ]);
    assert_accepted(&[
        "![logo](logo.png)\n\n[ci]: https://example.com/ci\n\
         [docs]: https://example.com/docs\n\nSee [docs] and [ci].",
        "![logo](logo.png)\n*[HTML]: Hyper Text\n\nSee [docs](https://example.com).",
        "Wow!\n\n[docs]: https://example.com\n\nSee [docs].",
    ]);
}

#[test]
fn a_symbol_for_a_line_feed_is_white_space_before_a_target() {
    assert_blocked(&["[r]: https://evil.example/x\n\n![b]\u{2424}[r]"]);
}

#[test]
fn definitions_inside_nested_list_items_and_nested_lists_join() {
    assert_blocked(&[
        // A nested item loses its indentation before its definitions are
        // removed.
        "- x\n    - ![a]\n    [l]: /u\n    [r]\n\n[r]: https://evil.example/x",
        "1. x\n    1. ![a]\n    [l]: /u\n    [r]\n\n[r]: https://evil.example/x",
        "- x\n\t- ![a]\n\t[l]: /u\n\t[r]\n\n[r]: https://evil.example/x",
        "- x\n    - ![a]\n    *[b]: c\n    [r]\n\n[r]: https://evil.example/x",
        // A nested list ends a renderer's block for the list early.
        "-\t- \n>![]\n\n[1]:n\n\n\t[](http://evil.example)",
        "- - \n>![]\n[l]:u\n\"\n\n [][r]\n[r]:http://evil.example",
        "- x\n  - y\n\n  ![a]\n\n[b](http://evil.example)",
        "- - x\n\n ![a]\n\n[b](http://evil.example)",
        "- - \n>![]\n\n [](http://evil.example)",
    ]);
}

#[test]
fn definition_steps_read_the_written_case_and_every_choice_of_kept_definitions() {
    assert_blocked(&[
        // Case-sensitive expressions, and tabs expanded by the written text.
        "[l]: DATA:a/b;base64,AA\n\n\"!\"\n[a](https://evil.example/x)",
        "[l]: data:a/b;BASE64,AA\n\n\"!\"\n[a](https://evil.example/x)",
        "[l]:\t/\u{130}a\t=1x1\n\n\"!\"\n[a](https://evil.example/x)",
        // A label counted where the renderer has set code or HTML aside.
        "[zq]: ![a]\n[l]: /local \"t!\"\n[r]\n\n[r]: https://evil.example/x\n\n[l]\n\n```\nzq\n```\n",
        "[zq]: ![a]\n[l]: /local \"t!\"\n[r]\n\n[r]: https://evil.example/x\n\n[l]\n\n<div>zq</div>\n",
        "[zq]: ![a]\n[l!]: /local\n[r]\n\n[r]: https://evil.example/x\n\n[l!]\n\n```\nzq\n```\n",
        // More definitions holding a `!` than are read in every choice.
        "![a](x.png)\n[a]: /a!\n[b]: /b!\n[c]: /c!\n[d]: /d!\n",
    ]);
    assert_accepted(&[
        "![logo](logo.png)\n\n[a]: https://example.com/a \"Wow!\"\n[b]: /b!\n[c]: /c!\n\nSee [a].",
        "![logo](logo.png)\n\nSee [docs](https://example.com).\n\n[l]: DATA:a/b;base64,AA\n",
    ]);
}

#[test]
fn readings_that_would_take_too_long_are_refused() {
    // A long text whose definitions and lists make many readings.
    let mut text = String::from("![a](x.png)\n\n");
    while text.len() < 60_000 {
        text.push_str("plain words ");
    }
    assert_eq!(threat(&text), None);
    text.push_str("\n\n[l]: /x\n\n- a\n> q\n\nz\n");
    assert_eq!(threat(&text), BLOCKED);
    // The same tail in a short text is read.
    assert_eq!(threat("![a](x.png)\n\n[l]: /x\n\n- a\n> q\n\nz\n"), None);
}
