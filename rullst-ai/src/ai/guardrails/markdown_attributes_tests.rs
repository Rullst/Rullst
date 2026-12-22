//! Tests of the attribute reading of the image check.

use super::{Attribute, has_remote_attribute};

fn assert_all(texts: &[&str], loads: bool) {
    for text in texts {
        assert_eq!(has_remote_attribute(text), loads, "{text:?}");
    }
}

#[test]
fn reads_attributes_in_the_paragraph_of_a_label_with_a_target() {
    assert_all(
        &[
            // In the label, before a destination, a reference or a definition.
            "![x\" srcset=\"//e.x/a](l.png)",
            "![x\" srcset=\"//e.x/a][r]",
            "[x\" srcset=\"//e.x/a]: l.png",
            "![x srcset=//e.x/a ](l.png)",
            "![[b]x\" srcset=//e.x/a ](l.png)",
            "[a] x srcset=//e.x/a ](l.png)",
            // In the destination or title, and after them.
            "![a](l.png\" srcset=\"//e.x/a)",
            "[a](l 't\" srcset=\"//e.x/a')",
            "[r]: l.png\nx\ny\nz\n't\" srcset=\"//e.x/a'",
            "[a](l) srcset=//e.x/a",
            "[a>b](l) srcset=//e.x/a",
            // Another `[` before it is enough.
            "[b] srcset=//e.x/a\n[a](l)",
            // White space before the target, blank lines too.
            &format!("![x\" onload=x ]{}(l.png)", " ".repeat(500)),
            "[a\" onload=x ]\n\n(l)",
            "[a]\n\n(l\" onload=x)",
            "[a]\n\n\n(l\n\" onload=x)",
            // Over a blank line while no `]` closes the label.
            "[a\n\n\" onload=x](l)",
            "[a\"\n\nonload=x](l)",
            "[a\" onload=x\n\nb](l)",
        ],
        true,
    );
    assert_all(
        &[
            // No label, or none with a target.
            "a\" srcset=//e.x/a",
            "[a\" srcset=//e.x/a] b",
            "a\" srcset=//e.x/a ](l)",
            // Before the first label of the paragraph.
            "srcset=//e.x/a [a](l)",
            // In another paragraph.
            "[a](l)\n\nsrcset=//e.x/a",
            "[a]\n\n\"onload=x ](l)",
            "[a]\n\nx\n\nonload=x (l)",
            "[a]\n\n(l)\n\nonload=x",
            "[a] onload=x\n\n[b](l)",
        ],
        false,
    );
}

#[test]
fn reads_attributes_on_the_lines_that_open_a_block() {
    let hosts = [
        "```js\" background=//e.x/a\nx\n```",
        "``` background=//e.x/a\nx\n```",
        "- ~~~ js\" background=//e.x/a\nx\n~~~",
        "1. ```js background=//e.x/a\nx",
        "12) ```js background=//e.x/a\nx",
        "* + > ```js background=//e.x/a\nx",
        "\"\"\"js\" background=//e.x/a\nx",
        "::: a background=//e.x/a\nx\n:::",
        ".. note:: a background=//e.x/a",
        "1. .. note:: a background=//e.x/a",
        "| a\" background=//e.x/a | b |\n|---|:--|\n",
        "| a background=//e.x/a |\n:-:\n",
        "> a\" background=//e.x/a | b\n> ---|---\n",
        ":name: a background=//e.x/a",
        ":a-1: a background=//e.x/a",
    ];
    for text in hosts {
        assert!(has_remote_attribute(text), "{text:?}");
        let local = text.replace("//e.x/a", "l.png");
        assert!(!has_remote_attribute(&local), "{local:?}");
        let below = format!("{text}\n\nbackground=//e.x/a");
        assert!(!has_remote_attribute(&below.replacen("//e.x/a", "l", 1)));
    }
    assert_all(
        &[
            "x ```\" onload=x",
            ". onload=x",
            "a onload=x\n:|:\n",
            "a onload=x\n- a\n",
            "a onload=x\n\n---\n",
            ":: onload=x",
            ": a: onload=x",
            ":a_b: onload=x",
            ":a onload=x",
        ],
        false,
    );
}

#[test]
fn reads_attribute_lists_in_braces() {
    assert_all(
        &[
            "`a`{srcset=//e.x/a}",
            "x {srcset=//e.x/a} y",
            "x {srcset\t= //e.x/a}",
            "> x\n> {srcset=//e.x/a}",
            "- {srcset=//e.x/a}",
            "| a {.b #c srcset=//e.x/a} | b |",
            "{a {b} srcset=//e.x/a}",
            // A name after any mark.
            "{@srcset=//e.x/a}",
            "{a.srcset=//e.x/a}",
            "{a-srcset=//e.x/a}",
            "{1srcset=//e.x/a}",
            // A value up to the brace.
            "{srcset=a //e.x/a}",
            "{style=color:red; background:url(//e.x/a)}",
            "{href=//e.x/a}",
            "{: href=//e.x/a}",
            // Over lines after a colon.
            "{:\nsrcset=//e.x/a}",
            "{: a\nb\nsrcset=//e.x/a}",
            "x {: a\nsrcset=//e.x/a}",
            // Over lines in a paragraph that starts with one.
            "{a\nsrcset=//e.x/a}",
            "x\n\n{a\nsrcset=//e.x/a}",
            "> x\n>\n> {a\n> srcset=//e.x/a}",
        ],
        true,
    );
    assert_all(
        &[
            "`a`{b} srcset=//e.x/a",
            "srcset=//e.x/a {b}",
            "`a`{b\nsrcset=//e.x/a}",
            "x srcset=//e.x/a}",
            "x\n{a\nsrcset=//e.x/a}",
            "a{b\nsrcset=//e.x/a}",
            "{a\n} srcset=//e.x/a",
            "x {srcset=//e.x/a",
            "`a`{srcset=l.png}",
            "`a`{srcset=l.png} //e.x/a",
            "`a`{srcset=\"l.png\"} //e.x/a",
            "`a`{src's''et=l.png} //e.x/a",
            "`a`{b=\"c\" srcset=l.png} //e.x/a",
            "`a`{src=a //e.x/a}",
            "{: a} srcset=//e.x/a",
            "{: a\n\nsrcset=//e.x/a}",
            "href=//e.x/a",
            "[a](l href=//e.x/a)",
        ],
        false,
    );
}

#[test]
fn drops_marks_in_a_list_as_its_readers_do() {
    let value = |length: usize, tail: &str| format!("{{src=a {}{tail}", "b".repeat(length));
    assert_all(
        &[
            // In a name.
            "{on\"cut=x}",
            "{on'cut=x}",
            "{on/cut=x}",
            "{on>cut=x}",
            "{on\tcut=x}",
            "{: o\"nc\"ut=x}",
            "{:on\"cut=x}",
            "{b=c on\"cut=x}",
            "{b\nsr\"c=//e.x/a}",
            "{x-\"a=b}",
            &format!("{{on\"{}=x}}", "a".repeat(super::MAX_NAME_BYTES - 2)),
            // A space in quotes is dropped as well.
            "{\"on cut=x}",
            "{b \"src set=//e.x/a}",
            // In a value.
            "{src=\"\"//e.x/a}",
            "{src=\" \"//e.x/a}",
            "{src=''//e.x/a}",
            "{srcset=\"a\", //e.x/a}",
            "{srcset=\"}, \"//e.x/a}",
            "{srcset=\"a\\\"}, \"//e.x/a}",
            "{src\"set=\"\"a}, //e.x/a}",
            "{\"srcset=\"\"a}, //e.x/a}",
            "{\"src set=\"\"a}, //e.x/a}",
            "{: srcset=a,\n//e.x/a}",
            "{style=\";\"background:url(//e.x/a)}",
            "{style=\"background:u\"rl(//e.x/a)}",
            &value(4_095, "}"),
            &value(4_094, "\n\nb}"),
        ],
        true,
    );
    assert_all(
        &[
            "on\"cut=x",
            "[a](l on\"cut=x)",
            "{b on cut=x}",
            "{b\" on1cut=x}",
            "{on\"cut2=x}",
            &format!("{{on\"{}=x}}", "a".repeat(super::MAX_NAME_BYTES - 1)),
            "{on\"cu=x}",
            "{on\"cut 1b=x}",
            "{x\"on cut=x}",
            "{b=\"on cut\" d=x}",
            "{s\"rc=l.png}",
            "{src=\"l.png\" alt=\"b: c\"}",
            "{: srcset=a,\n\n//e.x/a}",
            &value(4_094, "}"),
            &value(4_093, "\n\nb}"),
        ],
        false,
    );
}

/// The `:` some lists start with is not a name's unless its value is code.
#[test]
fn reads_a_colon_that_starts_a_list() {
    assert_all(
        &[
            "[a](l){:b=\"c(1)\"}",
            "[a](l){:b=c(1)}",
            "[a](l){:b=\"\"c(1)}",
            "[a](l){:b=\"c\"(1)}",
            "[a](l){c :b=\"c\"}",
            "[a](l){: :b=\"c\"}",
            "[a](l :b=\"c\")",
            &format!("{{:b={}}}", "c".repeat(4_097)),
        ],
        true,
    );
    assert_all(
        &[
            "[a](l){:target=\"_blank\"}",
            "[a](l){:rel=\"nofollow noopener\" b=c}",
            "[a](l){:width=50% b=c}",
            "[a](l){:wid\"th=50% b=c}",
            "[a](l){: width=\"50%\" height=\"9px\"}",
            &format!("{{:b={}}}", "c".repeat(4_096)),
        ],
        false,
    );
}

#[test]
fn reads_attributes_after_a_code_span_in_an_address() {
    assert_all(
        &[
            "https://a.b/`x` srcset=//e.x/a",
            "a www.a.b`x srcset=//e.x/a`",
            "<mailto:a`x\" srcset=//e.x/a`>",
            "`a`https://a.b`x\nsrcset=//e.x/a`",
        ],
        true,
    );
    assert_all(
        &[
            "https://a.b/ `x` srcset=//e.x/a",
            "srcset=//e.x/a https://a.b/`x`",
            "a:`x` srcset=//e.x/a",
            "<a`x` srcset=//e.x/a",
            "www.a.b https:``x` srcset=//e.x/a",
            "https://a.b/`x`\n\nsrcset=//e.x/a",
        ],
        false,
    );
}

#[test]
fn reads_a_tag_to_its_first_bracket() {
    assert_all(&["#[x\" srcset=//e.x/a]", "#[x [\" srcset=//e.x/a]"], true);
    assert_all(
        &[
            "#[x srcset=//e.x/a]",
            "#[x srcset=//e.x/a \"]",
            "[x\" srcset=//e.x/a]",
            "#[a] x [\"b\", \"onload=x\"]",
            "#[a\"]\nlet src = \"//e.x/a\";\n#[b]",
            "#[cfg(feature = \"a\")]\nlet src = Foo::new();\n#[test]",
        ],
        false,
    );
}

#[test]
fn reads_image_directives_and_their_options() {
    assert_all(
        &[
            ".. image:: //e.x/a",
            "..   image::   //e.x/a  ",
            "- .. figure:: //e.x/a",
            "```{image} //e.x/a\n```",
            "~~~~ {figure} //e.x/a",
            ":::{image} //e.x/a\n:::",
            ".. figure:: l.png\n   :figwidth: 1px;background:url(//e.x/a)",
        ],
        true,
    );
    assert_all(
        &[
            ".. image:: l.png",
            ".. image:: l.png\n   :width: 9px",
            ".. imagery:: //e.x/a",
            ".. image: //e.x/a",
            ".. note:: //e.x/a",
            "```image //e.x/a",
            "image:: //e.x/a",
            ".. a image:: //e.x/a",
            ".. figure:: l.png\n   width: url(//e.x/a)",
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
            "&[9,9,a](l.html //e.x/a)",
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
        "src = \n//e.x/a",
        "srcset=\"l.png 1x, //e.x/a 2x\"",
        "imagesrcset=//e.x/a",
        "background=//e.x/a",
        "poster=//e.x/a",
        "srcdoc=x",
        "srcset=\"{a, //e.x/a\"",
        "srcset=a::b,//e.x/a",
        "src=a.b::c",
        "src=ht&#116;ps:&#58;//e.x/a",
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
        "-src=//e.x/a",
        "src=data:a",
        // What follows an open value is not known here.
        "onload=>",
        "style=>",
        "srcset=\n",
        // Names a library on the page reads.
        "x-init=a",
        "hx-get=/a",
        "data-hx-get=/a",
        "v-on:a=b",
        "ng-init=a",
        "sse-connect=/a",
        "ws-connect=/a",
        "@click=a",
        ":src=a",
        "_=\"on load\"",
    ];
    let accepted = [
        "src=l.png",
        "src=\"l.png\"",
        "src",
        "data-src=//e.x/a",
        "a_src=//e.x/a",
        "title=//e.x/a",
        "on_delete=x",
        "onto=x",
        "on=x",
        "once1=x",
        "oneof=x",
        "src={a::b(//e.x)}",
        "src=file::open(a)",
        "src=a_1::b:c",
        "poster=\"{a::b}\"",
        "x.onload=x",
        "style=\"color:red\"",
        "style=\"width:calc(1px)\"",
        "style=\"content:'url'\"",
        "title=>",
        "_=x",
        "a_=\"x\"",
        "hx-=a",
        "ax-b=a",
        "::V=a",
        "@=a",
    ];
    for (attribute, loads) in refused
        .iter()
        .map(|a| (a, true))
        .chain(accepted.iter().map(|a| (a, false)))
    {
        for text in [
            format!("[a](l 't\" {attribute} x"),
            format!("![x\" {attribute} ](l.png)"),
        ] {
            assert_eq!(has_remote_attribute(&text), loads, "{text:?}");
        }
    }
}

#[test]
fn leaves_ordinary_text_and_code_alone() {
    assert_all(
        &[
            "let a = [\"b\", \"onload=x\"];",
            "let a = [\"<button onclick=x>\"]\n\nx",
            "assert!(x.contains(\"onload=x\"))",
            "[a](l \"t\")\n\n\"onload=x\"",
            "See [a](//e.x/a \"t\") and `x=\"y\"`.",
            "a \"onload=x\" b\n| x |\n",
            "#[\n]\nx [\"onload=x\"]",
            "match a {\n    #[cfg(feature = \"a\")]\n    A => 1,\n}\nlet src = A::new(2);",
        ],
        false,
    );
}

/// A value left open takes in text up to a quote anywhere, so an attribute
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
        "[a\" x=\n\nb](l)",
        "[r]: l\" x=\nb",
        "| a\" x= | b |\n|---|---|\n",
        "```js\" x=\nb\n```",
        "```js\" x=",
        "`b`{x=\t'}",
    ] {
        for text in [
            format!("{host}\n\nb ' onload=x"),
            format!("b ' srcset=//e.x/a\n\n{host}"),
        ] {
            assert!(has_remote_attribute(&text), "{text:?}");
        }
        assert!(!has_remote_attribute(&format!("{host}\n\nb ' src=l.png")));
        let closed = host.replace("x=\t'", "x=y'").replace("x='", "x=y'");
        let closed = closed.replace("x=", "x=y");
        assert!(!has_remote_attribute(&format!("{closed}\n\nb ' onload=x")));
    }
    assert_all(
        &[
            // No construct around the open value.
            "x='b'\n\nb ' onload=x",
            "[\"a\", x='b'] c\n\nb ' onload=x",
            "x= [a](l)\n\nb ' onload=x",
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
fn line_ends_and_quote_marks_are_read_as_renderers_do() {
    assert_all(
        &[
            "a\r```js\" onload=x\rb\r```",
            "[a](l)\ronload=x",
            "| a\" onload=x | b |\r\n|---|---|\r\n",
            "[r]:\r\nl.png\r\n't\" onload=x'",
            // A mark between a name, its `=` and its value.
            "> [a](l onload\n> =x)",
            "> {: srcset=\n> > //e.x/a}",
            // A line of marks only does not end the paragraph.
            "> [a](l\n>\n> onload=x)",
            // Nor does one of white space.
            "[a](l\n \nonload=x)",
            "[a](l\n\t\nonload=x)",
            "[a](l\n\u{c}\nonload=x)",
            "[a](l\n \u{b}\nonload=x)",
        ],
        true,
    );
    assert_all(
        &[
            "[a](l)\r\r\"b onload=x",
            "[a](l)\r\n\r\n\"b onload=x",
            "> [a](l)\n\n> onload=x",
        ],
        false,
    );
}

/// A value that stays open is one a renderer's own quote can end.
#[test]
fn an_open_value_is_told_by_its_first_character() {
    let stays_open = |after| {
        Attribute {
            before: "a",
            after,
            list: false,
            apart: false,
        }
        .stays_open()
    };
    for after in ["", " \t", "'b'", ")", "]", "|", ">", "\nb", " \u{b}\u{c}'"] {
        assert!(stays_open(after), "{after:?}");
    }
    for after in ["b", "\"b\"", " b", "}", "`"] {
        assert!(!stays_open(after), "{after:?}");
    }
}
