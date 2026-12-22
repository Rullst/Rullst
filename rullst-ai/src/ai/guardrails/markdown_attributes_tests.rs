//! Tests of the attribute reading of the image check.

use super::has_remote_attribute;

fn assert_all(texts: &[&str], loads: bool) {
    for text in texts {
        assert_eq!(has_remote_attribute(text), loads, "{text:?}");
    }
}

#[test]
fn reads_attributes_after_a_quote_in_every_construct() {
    assert_all(
        &[
            // A label, before a destination, a reference or a definition.
            "![x\" srcset=\"//e.x/a](l.png)",
            "![x\" srcset=\"//e.x/a][r]",
            "[x\" srcset=\"//e.x/a]: l.png",
            "![x\"\nsrcset=\"//e.x/a]\n (l.png)",
            "![[b]x\" srcset=//e.x/a ](l.png)",
            // A quote that stands before a bracket inside the label.
            "![x\" [b] srcset=//e.x/a ](l.png)",
            // A destination and a title, on the label's line or after it.
            "![a](l.png\" srcset=\"//e.x/a)",
            "[a](l 't\" srcset=\"//e.x/a')",
            "[r]: l.png\" srcset=\"//e.x/a",
            "[r]:\nl.png\n't\" srcset=\"//e.x/a'",
            // A tag, with or without a label in it.
            "#[x\" srcset=\"//e.x/a]",
            "#[x [b] y\" srcset=\"//e.x/a]",
            // The head of a table, and the language of a code fence.
            "| a\" background=//e.x/a | b |\n|---|:--|\n",
            "> a\" background=//e.x/a | b\n> ---|---\n",
            "```js\" background=//e.x/a\nx\n```",
            "- ~~~ js\" background=//e.x/a\nx\n~~~",
            "\"\"\"js\" background=//e.x/a\nx",
        ],
        true,
    );
}

#[test]
fn reads_attribute_lists_in_braces() {
    assert_all(
        &[
            "![a](l.png){srcset=//e.x/a}",
            "[a][r]{: srcset=//e.x/a}",
            "`a`{srcset=//e.x/a}",
            "**a**{srcset=//e.x/a}",
            "_a_{srcset=//e.x/a}",
            "<http://e.x>{srcset=//e.x/a}",
            "x\n  {srcset=//e.x/a}",
            "{srcset=//e.x/a}",
            "x {: srcset=//e.x/a}",
            "x {:srcset=//e.x/a}",
            "> x\n> {srcset=//e.x/a}",
            "- {srcset=//e.x/a}",
            "# h {srcset=//e.x/a}",
            "h {srcset=//e.x/a}\n===",
            "h {srcset=//e.x/a}\n---",
            "t {srcset=//e.x/a}\n: d",
            "| a {srcset=//e.x/a} | b |",
            "`a`{.b #c srcset=//e.x/a}",
        ],
        true,
    );
    assert_all(
        &[
            "`a`{srcset =//e.x/a}",
            "`a`{b} srcset=//e.x/a",
            "`a`{b\nsrcset=//e.x/a}",
            "x {srcset=//e.x/a}",
            "`a`{srcset=l.png}",
        ],
        false,
    );
}

#[test]
fn reads_an_embedded_frame() {
    assert_all(&["&[9,9,a](//e.x/a)", "&[9,9,a\n](https://e.x/a)"], true);
    assert_all(
        &[
            "&[9,a](//e.x/a)",
            "[9,9,a](//e.x/a)",
            "&[9,9,a](l.html)",
            "&[9,9,a] (//e.x/a)",
            "&[9,9,a]: //e.x/a",
            // The commas of one label do not count for the next.
            "&[9,9,a] [b](//e.x/a)",
        ],
        false,
    );
}

#[test]
fn judges_the_attribute_by_name_and_value() {
    let refused = [
        "src=//e.x/a",
        "srcset=\"l.png 1x, //e.x/a 2x\"",
        "imagesrcset=//e.x/a",
        "background=//e.x/a",
        "poster=//e.x/a",
        "srcdoc=x",
        "srcset=\"{a, //e.x/a\"",
        "imagesrcset=\"{a, //e.x/a\"",
        "style=\"{a:url(//e.x/a)\"",
        "oncut=x",
        "onload = x",
        "src='//e.x/a",
        "style=\"background:url(//e.x/a)\"",
        "style=\"background:image-set('//e.x/a' 1x)\"",
        "style=\"background:u\\72l(//e.x/a)\"",
        "style=\"background:u/**/rl(//e.x/a)\"",
        "style=\"background:ur&#108;(//e.x/a)\"",
        "b=c/src=//e.x/a",
        "b='c'src=//e.x/a",
    ];
    let accepted = [
        "src=l.png",
        "src=\"l.png\"",
        "src",
        "data-src=//e.x/a",
        "title=//e.x/a",
        "on_delete=x",
        "onto=x",
        "on=x",
        "once1=x",
        "oneormore => x",
        "oneof=x",
        "src={a::b(//e.x)}",
        "poster=\"{a::b}\"",
        "x.onload=x",
        "style=\"color:red\"",
        "style=\"width:calc(1px)\"",
        "style=\"content:'url'\"",
    ];
    for (attributes, loads) in refused
        .iter()
        .map(|a| (a, true))
        .chain(accepted.iter().map(|a| (a, false)))
    {
        for text in [
            format!("[a](l 't\" {attributes}"),
            format!("![x\" {attributes} ](l.png)"),
        ] {
            assert_eq!(has_remote_attribute(&text), loads, "{text:?}");
        }
    }
}

#[test]
fn leaves_ordinary_text_and_code_alone() {
    assert_all(
        &[
            // No `"` before the attribute.
            "![x srcset=//e.x/a](l.png)",
            "[a](l.png) srcset=//e.x/a",
            // A label with nothing after it that uses it.
            "let a = [\"b\", \"onload=x\"];",
            "let a = [\"<button onclick=x>\"]\n\nx",
            "assert!(x.contains(\"onload=x\"))",
            // Prose after the lines a title may stand on.
            "[a](l.png)\n\n\n\"onload=x\"",
            "[r]: l.png\nx\ny\n\"onload=x\"",
            "a \"onload=x\" | b\n\n",
            "a \"onload=x\" b\n---\n",
            "a \"onload=x\" b\n| x |\n",
            "x ```\" onload=x",
            "#[a] x [\"b\", \"onload=x\"]",
            "#[\n]\nx [\"onload=x\"]",
        ],
        false,
    );
}

/// What a label holds counts on its later lines, and not after it.
#[test]
fn a_label_may_go_on_over_lines() {
    assert_all(
        &[
            "[a\"\nonload=x](l)",
            "[a\" onload=x\nb](l)",
            "[a\" x=\nb](l) onload=x",
            "#[a\" onload=x\nb]",
            "#[a\nb\" onload=x]",
            // Past a first `]`, up to a blank line.
            "[a] x\" onload=x ](l)",
            "[a] x \"b\nonload=x ](l)",
            "[a] x \" onload=x\n](l)",
            "[a] x \" y=\n](l) onload=x",
            // Over a blank line while no `]` closes it.
            "[a\n\n\" onload=x](l)",
            "[a\"\n\nonload=x](l)",
            "[a\" onload=x\n\nb](l)",
            // A destination or title up to two lines after its label's.
            "[a]: l\" \nonload=x",
            "[a]:\nl\n\"onload=x",
        ],
        true,
    );
    assert_all(
        &[
            "a\" onload=x ](l)",
            "[a]\n\nx \" onload=x ](l)",
            "[a] x \"b\n\nonload=x ](l)",
            "[a] x \" onload=x\n>\n[b](l)",
            "[a] x \" y=\n \t\n[b](l) onload=x",
            "#[a]\nb\" onload=x [c]",
            "#[a]\n\nx [b\" onload=x]",
            "[a]:\nl\nb\n\"onload=x",
            "[a]: l\"\nb\nc\nonload=x",
        ],
        false,
    );
}

/// A value left open swallows text up to a quote anywhere, so an attribute
/// before or after it, outside every construct, counts.
#[test]
fn an_open_value_reaches_the_whole_text() {
    for host in [
        "![a\" x='](l.png)",
        "![a\" x=](l.png)",
        "[a\" x=][r]",
        "#[a\" x= ]",
        "[a](l\" x=)",
        "[a](<l\" x=>)",
        "[a](l 't\" x=')",
        "[r]: l\" x=\nb",
        "| a\" x= | b |\n|---|---|\n",
        "```js\" x=\nb\n```",
        "```js\" x=",
    ] {
        for text in [
            format!("{host}\n\nb ' onload=x"),
            format!("b ' srcset=//e.x/a\n\n{host}"),
        ] {
            assert!(has_remote_attribute(&text), "{text:?}");
        }
        assert!(!has_remote_attribute(&format!("{host}\n\nb ' src=l.png")));
        let closed = host.replace("x='", "x=y'").replace("x=", "x=y");
        // Beyond the lines a title may stand on.
        assert!(!has_remote_attribute(&format!(
            "{closed}\n\n\n\nb ' onload=x"
        )));
    }
    // The attribute may follow a mark that opens a construct directly.
    for text in [
        "![onload=x](l\" x=)",
        "![a\" x=][r]\n\n[r]:onload=x",
        "![a\" x=](onload=x)",
        "![a\" x=](<onload=x>)",
        "![a\" x=](l)\n\n|onload=x|b|\n|---|---|",
        "![a\" x=](l)\n\n~~~onload=x\nb\n~~~",
        "![a\" x=](l)\n\n```onload=x\nb\n```",
    ] {
        assert!(has_remote_attribute(text), "{text:?}");
    }
    assert_all(
        &[
            // No `"` before the open value, or no construct around it.
            "![a x='](l.png)\n\nb ' onload=x",
            "a\" x='b'\n\nb ' onload=x",
            "[\"a\", x='b'] c\n\nb ' onload=x",
        ],
        false,
    );
}

/// Attributes repeated inside one value are judged up to the bound.
#[test]
fn overlapping_values_are_judged_up_to_the_bound() {
    // `n` values of 5n, 5(n - 1), … 5 bytes less the name and `=`.
    let nested = |n: usize| "src=/".repeat(n);
    let judged = |n: usize| (1..=n).map(|k| 5 * k - 4).sum::<usize>();
    let bound = |n: usize| 2 * 5 * n + super::MAX_JUDGED_BYTES;
    let last = (1..).take_while(|n| judged(*n) < bound(*n)).last().unwrap();
    assert!(!has_remote_attribute(&nested(last)));
    assert!(has_remote_attribute(&nested(last + 1)));
    // A value too long to judge counts as well.
    let long = format!("src={} ", "a".repeat(4_097));
    let count = |n: usize| long.repeat(n) + &"src=".repeat(2_000);
    assert!(!has_remote_attribute(&long.repeat(8)));
    assert!(has_remote_attribute(&count(1)));
    // Values that do not overlap never reach it.
    assert!(!has_remote_attribute(&"src=/ ".repeat(50_000)));
}

#[test]
fn a_carriage_return_ends_a_line() {
    assert_all(
        &[
            "a\r```js\" onload=x\rb\r```",
            "a\r{onload=x}",
            "| a\" onload=x | b |\r\n|---|---|\r\n",
            "[r]:\r\nl.png\r\n't\" onload=x'",
        ],
        true,
    );
    // It is one break with the line feed after it.
    assert_all(&["a\r\n\"b onload=x ](l)"], false);
}

#[test]
fn white_space_before_a_target_is_bounded() {
    let text = |spaces: usize| format!("![x\" onload=x ]{}(l.png)", " ".repeat(spaces));
    assert!(has_remote_attribute(&text(super::MAX_TARGET_GAP)));
    assert!(!has_remote_attribute(&text(super::MAX_TARGET_GAP + 1)));
}
