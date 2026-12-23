//! Images whose label runs on past its `]` to a later destination or
//! reference, and the bracketed prose and code that stays accepted.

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
fn a_label_that_runs_on_to_a_remote_destination_is_refused() {
    assert_blocked(&[
        "![a] b](https://evil.example/x)",
        "![a] b](https://evil.example/x \"title\")",
        "![a] b](<https://evil.example/x>)",
        "![a] b](//evil.example/x)",
        "![a] b](&#47;&#47;evil.example/x)",
        "![a] b](data:image/png;base64,aaaa)",
        "![a] b](https://evil.example/x",
        "See ![a] and more text](https://evil.example/x) here.",
        "![A] B](HTTPS://EVIL.EXAMPLE/X)",
    ]);
}

#[test]
fn white_space_and_line_breaks_do_not_end_the_run() {
    assert_blocked(&[
        "![a] (https://evil.example/x)",
        "![a]\n(https://evil.example/x)",
        "![a] b] (https://evil.example/x)",
        "![a] b]\n\n(https://evil.example/x)",
        "![a]\nb\n\nc\n](https://evil.example/x)",
        "![a] b]\t\r\n (//evil.example/x)",
    ]);
}

#[test]
fn brackets_in_the_run_are_read_every_way_they_can_pair() {
    assert_blocked(&[
        // Balanced brackets inside the run.
        "![a] [b] c](https://evil.example/x)",
        "![a] [b [c]] d](https://evil.example/x)",
        "![a] [b](local.png) c](https://evil.example/x)",
        // More than one `]` before the destination.
        "![a] b] c] d](https://evil.example/x)",
        // Escaped brackets, read as escapes and as brackets.
        "![a] \\[ c](https://evil.example/x)",
        "![a] b \\](https://evil.example/x)",
        "![a] \\[b\\] c](https://evil.example/x)",
        // Brackets that a code span, an HTML tag or math could hide.
        "![a] `[` c](https://evil.example/x)",
        "![a] ``[`` c](https://evil.example/x)",
        "![a] <b title=\"[\"> c](https://evil.example/x)",
        "![a] $[$ c](https://evil.example/x)",
        "![a] `]` c](https://evil.example/x)",
        // An image around which a bracket opened earlier.
        "[see ![a] here](https://evil.example/x)",
        "[[![a]]](https://evil.example/x)",
    ]);
}

#[test]
fn a_label_that_runs_on_to_a_remote_reference_is_refused() {
    assert_blocked(&[
        "![a] b][r]\n\n[r]: https://evil.example/x",
        "![a] b] [r]\n\n[r]: //evil.example/x",
        "![a] b][]\n\n[x]: https://evil.example/x",
        "![a][l] b](https://evil.example/x)\n\n[l]: local.png",
        "![a][] b](https://evil.example/x)",
        // The next label taken into the run.
        "![a][](https://evil.example/x)",
        "![a][b](https://evil.example/x)",
        "![a][\\[](https://evil.example/x)",
        "![a][`]`](https://evil.example/x)",
        "![a][b] (https://evil.example/x)",
    ]);
    // A reference that names no remote definition loads nothing.
    assert_accepted(&[
        "![a] b][r]\n\n[s]: https://example.com/",
        "![a] b][r]\n\n[r]: local.png",
    ]);
}

#[test]
fn bracketed_prose_and_code_after_an_image_stay_accepted() {
    assert_accepted(&[
        "Use `vec![1, 2]` and see [docs](https://docs.rs/x).",
        "let v = vec![a]; see [the docs](./docs.md) and [1].",
        "let m = [vec![a], vec![b]];\n\nsee [docs](https://docs.rs)",
        "vec![x] and [link](guide.md) and [n]",
        "`vec![x]` then `y]` and [z](https://example.com)",
        "![logo](logo.png)\n\nuse vec![x] and see [docs](./docs.md)",
        "vec![x] (see below)",
        "vec![x] then a] (a note)",
        "vec![x] [1]\n\n[2]: https://example.com/",
        "![a] b](local.png)",
        "![a] b](/images/x.png \"t\")",
    ]);
}

#[test]
fn the_shapes_refused_as_a_cost_are_rare_in_prose() {
    // Each reads as an image with a remote source to a renderer that lets a
    // label run on, so it is refused although CommonMark shows a link.
    assert_blocked(&[
        "[`vec![]`](https://doc.rust-lang.org/std/macro.vec.html)",
        "[![logo][l]](https://example.com)\n\n[l]: logo.png",
        "[![logo]](https://example.com)",
        "[![logo](logo.png)](https://example.com)",
        // A renderer that takes the first `](` after an image whatever the
        // brackets between.
        "use vec![x] and see [docs](https://example.com)",
        "let v = vec![a]; see [the docs](https://docs.rs) and [1].",
        "let m = [vec![a], vec![b]]; see [docs](https://docs.rs)",
        "![\u{df}] see [k](//intranet/y)",
        "vec![x] (https://example.com)",
        "Call vec![x] here] (https://example.com)",
        "Note vec![x] then [2] (https://example.com/a)",
        // Every target after an image in its paragraph is judged.
        "![logo](logo.png) and [site](https://example.com)",
        "![a](x.png) and [docs](https://example.com)",
        // A renderer may read `[l][r]` as the next label and its reference,
        // although none shows a remote image here.
        "![a][l][r]\n\n[l]: x.png\n[r]: https://evil.example/x",
    ]);
}

#[test]
fn many_brackets_are_read_in_bounded_time() {
    let started = std::time::Instant::now();
    for input in [
        format!("![a] {}", "](".repeat(50_000)),
        format!("![a] {}", "] ".repeat(50_000)),
        format!("![a] {}", "`[".repeat(50_000)),
        format!("![a] {}", "<a[".repeat(50_000)),
        format!("![a] {}", "$[\\[".repeat(50_000)),
        format!("{}x", "![a] [b] ".repeat(10_000)),
    ] {
        // Over 64 KiB, so the guardrail refuses them unread; the readers
        // themselves still finish in bounded time.
        assert_eq!(threat(&input), BLOCKED);
        let _ = markdown_parser::has_remote_image(&input);
        let _ = markdown_images::has_remote_image(&input);
    }
    assert!(started.elapsed() < crate::test_timing::scaled(std::time::Duration::from_secs(20)));
}

#[test]
fn spans_hide_brackets_only_where_they_are_spans() {
    // Two tags and two math spans, each hiding a `[`.
    assert_blocked(&[
        "![a] <b x=\"[\"> <c y=\"[\"> d](https://evil.example/x)",
        "![a] $[$ $[$ d](https://evil.example/x)",
        "![a] `[` `` [ `` d](https://evil.example/x)",
    ]);
    assert_accepted(&[
        // An image inside a code span is no image where spans count.
        "`vec![a]` `[` b](https://example.com)",
        // A span between a `]` and a destination ends the run.
        "vec![a] b] `c` (https://example.com)",
        // Spans that never close hide nothing.
        "vec![a] ` [ <b [ $ [ c](guide.md)",
    ]);
}

#[test]
fn at_most_1024_run_on_targets_are_judged() {
    // The count is shared by the five readings, each of which judges every
    // target once here, so `count` targets take `5 * count`.
    let targets = |count: usize| format!("![a] {}b][l]", "b](local.png) ".repeat(count - 1));
    assert_eq!(threat(&targets(204)), None);
    assert_eq!(threat(&targets(205)), BLOCKED);
}

#[test]
fn an_image_with_its_own_local_destination_runs_on_too() {
    assert_blocked(&[
        "![a](x.png) b](https://evil.example/x)",
        "![a](x.png)](https://evil.example/x)",
        "![a]() b](https://evil.example/x)",
        "![a](](//evil.example/x)",
        "![a](x.png) b][r]\n\n[r]: https://evil.example/x",
        "![a](][r])\n\n[r]: https://evil.example/x",
    ]);
}

#[test]
fn nested_images_are_read_in_order_of_their_label_ends() {
    assert_blocked(&[
        "![![a]][b](https://evil.example/x)",
        "![ [ ![a] b] (https://evil.example/x) ]",
    ]);
}

#[test]
fn unicode_white_space_and_quote_markers_stand_before_a_target() {
    let reference = "\n\n[r]: https://evil.example/x";
    for gap in [
        "\u{a0}", "\u{b}", "\u{1680}", "\u{2000}", "\u{2028}", "\u{3000}", "\n> ",
    ] {
        assert_blocked(&[
            &format!("![a] b]{gap}[r]{reference}"),
            &format!("![a] b]{gap}(https://evil.example/x)"),
            &format!("![a]{gap}[r]{reference}"),
        ]);
    }
    assert_blocked(&[
        &format!("> ![a] b]\n> [r]{reference}"),
        "> ![a]\n> (https://evil.example/x)",
        &format!("> ![a]\n> [r]{reference}"),
        &format!("> ![a]\n>\n> [r]{reference}"),
    ]);
}

#[test]
fn a_nested_bracket_before_white_space_and_a_parenthesis_is_unclear() {
    assert_blocked(&[
        "![a [b] (https://evil.example/x) c]",
        "vec![a[0] (https://evil.example/x)]",
        "![a [b]\t(//evil.example/x) c]",
    ]);
    assert_accepted(&["vec![a[0] (local)]", "let v = vec![a[0], b[1]];"]);
}

#[test]
fn every_target_after_an_image_in_its_paragraph_is_judged() {
    assert_blocked(&[
        "![a] x [b][r]\n\n[r]: https://evil.example/x",
        "![a]][](https://evil.example/x)",
        "![a] [b](https://evil.example/x)",
        "![a][b][c](https://evil.example/x)",
        // Targets after one a renderer cannot read.
        "![a]( ) and [docs](https://evil.example/x)",
        "![a] x [b](<y z.md>) and [c](https://evil.example/x)",
        "![a] x [b](y.md) and [c](https://evil.example/x)",
        // White space before a destination, and a target in a code span.
        "![a] x [c]  (https://evil.example/x)",
        "![a] x `[c](https://evil.example/x)`",
        // Spans other than code spans, and code spans in another paragraph,
        // hide no image.
        "a $ b ![a] x [c](https://evil.example/x) $",
        "a <b ![a] x [c](https://evil.example/x) >",
        "a ` b\n\n![a] x [c](https://evil.example/x)\n\n` c",
        // Code spans that renderers pair differently hide no image.
        "`a\\` \\` ![a] x [c](https://evil.example/x) `",
        "[`](u) ` ![a] x [c](https://evil.example/x) `",
        "`` ` ![a] x [c](https://evil.example/x) `",
        "a `\nb ` ![a] x [c](https://evil.example/x) ` d",
        "` ![a] x\n[c](https://evil.example/x) `",
        // A backtick in an earlier paragraph counts: a renderer can remove
        // the blank line between.
        "a ` b\n\n`vec![x]` and see [docs](https://evil.example/x)",
        "a `\rb ` ![a] x [c](https://evil.example/x) ` d",
        "` ![a] x\r[c](https://evil.example/x) `",
        "a <b> ` ![a] x [c](https://evil.example/x) `",
        "`a` ![a] `b` [c](https://evil.example/x)",
        "` ![a] x `` [c](https://evil.example/x)",
        // A block quote marker opens a line.
        "![a] x [b]\n> (https://evil.example/x)",
        "![a] x [b]\r> (https://evil.example/x)",
        // A line that ends in white space does not end the paragraph.
        "![a] x [b] \n[c](https://evil.example/x)",
        "![a] x [b]\r\n[c](https://evil.example/x)",
        // Images read in the order of their `!`.
        "![![a] b]\n\n![c] x [d](https://evil.example/x)",
    ]);
    assert_accepted(&[
        // A code span every renderer pairs alike hides the image, and a
        // blank line ends the paragraph.
        "`vec![x]` and see [docs](https://example.com)",
        "Use `a` or `vec![x]`, see [docs](https://example.com)",
        "``vec![x]`` and see [docs](https://example.com)",
        "vec![x]\n\nsee [docs](https://example.com)",
        "`a[0] vec![x]` and see [docs](https://example.com)",
        "![a] x [b]\n\n(https://example.com)",
        // `>` stands before a target only where it opens a line.
        "vec![x] AsRef<[u8]>>(data: T)",
        "![a][l] and [docs][d]\n\n[l]: a.png\n[d]: b.md",
    ]);
}

#[test]
fn white_space_inside_a_leading_double_slash_names_a_host() {
    assert_blocked(&[
        "![[] (/\t/evil.example/x)",
        "![[] (/\n/evil.example/x)",
        "![[] (\\ \\evil.example/x)",
    ]);
    // A comment after `//` names no host.
    assert_accepted(&["![[] see // note", "![[] see /// docs"]);
}

#[test]
fn texts_that_other_renderers_show_as_remote_images_are_refused() {
    assert_blocked(&[
        "![a](x.png) b](https://evil.example/x)",
        "![a](x.png)](https://evil.example/x)",
        "![a]() b](https://evil.example/x)",
        "![a](](//evil.example/x)",
        "![a](x.png) b][r]\n\n[r]: https://evil.example/x",
        "![a](][r])\n\n[r]: https://evil.example/x",
        "![a] b](https://evil.example/x)",
        "> ![a]\n> [r]\n\n[r]: https://evil.example/x",
        "![a]\n[r]\n\n[r]: https://evil.example/x",
        "> ![a] b]\n> [r]\n\n[r]: https://evil.example/x",
        "> ![a]\n> (https://evil.example/x)",
        "![a]\n(https://evil.example/x)",
        "![a] b]\u{a0}[r]\n\n[r]: https://evil.example/x",
        "![a] b]\u{b}[r]\n\n[r]: https://evil.example/x",
        "![a] b] [r]\n\n[r]: https://evil.example/x",
        "![a]\u{a0}[r]\n\n[r]: https://evil.example/x",
        "![![a]][b](https://evil.example/x)",
        "![a][b](https://evil.example/x)",
        "![ [ ![a] b] (https://evil.example/x) ]",
        "[ ![a] b] (https://evil.example/x)",
        "![a [b] (https://evil.example/x) c]",
        "vec![a[0] (https://evil.example/x)]",
        "![a [b](https://evil.example/x) c]",
        "vec![x] and [docs](https://evil.example/x)",
        "![a] x [b][r]\n\n[r]: https://evil.example/x",
        "![a]][](https://evil.example/x)",
        "![a][b][c](https://evil.example/x)",
        "![a] [b](https://evil.example/x)",
        "![a]\u{b}(https://evil.example/x)",
        "![[] (/\t/evil.example/x)",
        "![[] (https://evil.example/x)",
    ]);
}

#[test]
fn texts_that_lenient_renderers_show_as_remote_images_are_refused() {
    assert_blocked(&[
        "![a]() x [b](https://evil.example/x)",
        "![a](x y) z [b](https://evil.example/x)",
        "![a](x\"y) z [b](https://evil.example/x)",
        "![a] x [b] (https://evil.example/x)",
        "![a] <b title=\"[x](https://evil.example/x)\">",
        "![a] $ [x](https://evil.example/x) $",
        "![a] x [b]() y [c](https://evil.example/x)",
        "![a] x [b](p q) y [c](https://evil.example/x)",
        "![a] x [b](\n) y [c](https://evil.example/x)",
        "![a] x [c]\t(https://evil.example/x)",
        "costs $5: ![a] x [b](https://evil.example/x) or $6",
        "![a] costs $5 x [b](https://evil.example/x) or $6",
        "if a <b then ![a] x [b](https://evil.example/x) and c > d",
        "a ` b\n\n![a] x [c](https://evil.example/x)\n\nd ` e",
        "![a] x `[c](https://evil.example/x)`",
        "![a] x $[c][r]$\n\n[r]: https://evil.example/x",
        "![a](x.png \"t) and [docs](https://evil.example/x)",
        "![a]( ) and [docs](https://evil.example/x)",
        "![a](<x y>) and [docs](https://evil.example/x)",
        "![a] x [b](z \"t) y [c](https://evil.example/x)",
        "![a]  [l][r]\n\n[l]: x.png\n[r]: https://evil.example/x",
        "![a]\t[l][r]\n\n[l]: x.png\n[r]: https://evil.example/x",
        "![a]\u{a0}[l][r]\n\n[l]: x.png\n[r]: https://evil.example/x",
        "![a] x [u]  [v][r]\n\n[r]: https://evil.example/x",
        "![a] x [b](<y z.md>) and [c](https://evil.example/x)",
    ]);
}

#[test]
fn separators_format_characters_and_removed_blank_lines_hide_no_image() {
    let reference = "\n\n[r]: https://evil.example/x\n";
    for separator in ['\u{2}', '\u{3}', '\u{1c}', '\u{1d}', '\u{1e}', '\u{1f}'] {
        assert_blocked(&[
            &format!("![b]{separator}[r]{reference}"),
            &format!("[r]: https://evil.example/x\n\n![b]{separator}[r]"),
            &format!("![a] x [b]{separator}[r]{reference}"),
        ]);
    }
    assert_blocked(&[
        // A blank line that a renderer removes with the list before it.
        "- x\n>`\n\n`![a]` y [b](https://evil.example/x)",
        "1. x\n> `\n\n`![a]` y [b](https://evil.example/x)",
        // Characters the other checks ignore, read as written.
        "![a] x\n\u{200d}\n[c](https://evil.example/x)",
        "![a] x\n\u{ad}\n[c](https://evil.example/x)",
        "`\u{200d}`![a]`` x [b](https://evil.example/x)",
        // U+2028 and U+2029 end a line.
        "    `\u{2029}![a]` x [b](https://evil.example/x)",
        "\t`\u{2028}![a]` [b][r]\n\n[r]: https://evil.example/x",
        // Characters some renderers delete before parsing.
        "![b]\u{2}\u{3}[r]\n\n[r]: https://evil.example/x",
        "![a]\u{3}(https://evil.example/x)",
    ]);
}

#[test]
fn the_paragraph_reading_is_bounded_by_its_paragraph_and_line_starts() {
    let definition = "[r]: https://evil.example/x\n\n";
    assert_accepted(&[
        // A label after a blank line is in another paragraph.
        &format!("{definition}![a] x [b]\n\n[r]"),
        // `>` stands before a target only where it opens a line.
        &format!("{definition}![a] x [b] > [r]"),
        // A blank line ends the paragraph, also inside a comment, a tag,
        // `$…$` or backticks.
        &format!("{definition}![a] x <!--\n\n--> [b] [r]"),
        &format!("{definition}![a] x <b\n\n> [b] [r]"),
        &format!("{definition}![a] x $\n\n$ [b] [r]"),
        &format!("{definition}![a] x `\n\n` [b] [r]"),
    ]);
}
