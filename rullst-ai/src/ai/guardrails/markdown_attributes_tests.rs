//! Tests of the attribute reading of the image check.

use super::has_remote_attribute;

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
        "1. - 2) .. note:: a background=//e.x/a",
        ">! .. note:: a background=//e.x/a",
        ": >! ```js background=//e.x/a\nx",
        ">! :a: b background=//e.x/a",
        "| a\" background=//e.x/a | b |\n|---|:--|\n",
        "| a background=//e.x/a |\n:-:\n",
        "| a background=//e.x/a | b |\n|===|===|\n",
        "| a background=//e.x/a | b |\n|---|---|x\n",
        "a background=//e.x/a | b\n: == : | c\n",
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
            "a onload=x\n===\n",
            "a onload=x\n| b | --- |\n",
            "! ```js onload=x",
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
            // Over lines after an `@`, and right after a code span or a
            // label.
            "x {@b\nsrcset=//e.x/a}",
            "`a`{.b\nsrcset=//e.x/a}",
            "[a]{.b\nsrcset=//e.x/a}",
            // Right after a target or an address in angle brackets.
            "[a](l){hx-get=a\n}",
            "[a](l \"t\"){%b%x-init=a\n}",
            "<https://a.b/>{srcset=//e.x/a\n}",
            "<a@b.c>{srcset=//e.x/a\n}",
            // Past an escaped brace.
            "x {: a\\}\nsrcset=//e.x/a}",
            "x {: a\\\\}\nsrcset=//e.x/a}",
            // Past a brace in quotes or in a comment.
            "x {: b=\"}\"\nsrcset=//e.x/a}",
            "x {: b='}'\nsrcset=//e.x/a}",
            "x {: %}%\nsrcset=//e.x/a}",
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
            "`a` {b\nsrcset=//e.x/a}",
            "x srcset=//e.x/a}",
            "x\n{a\nsrcset=//e.x/a}",
            "a{b\nsrcset=//e.x/a}",
            "a(b){\nsrcset=//e.x/a}",
            "<a>{\nsrcset=//e.x/a}",
            "<https://a.b/> {\nsrcset=//e.x/a}",
            "<a b:c>{\nsrcset=//e.x/a}",
            "{a\n} srcset=//e.x/a",
            "{: b=\"it's 'c'\" % '%\n} srcset=//e.x/a",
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
fn reads_attributes_after_a_code_span_in_an_address() {
    assert_all(
        &[
            "https://a.b/`x` srcset=//e.x/a",
            "a www.a.b`x srcset=//e.x/a`",
            "<mailto:a`x\" srcset=//e.x/a`>",
            "`a`https://a.b`x\nsrcset=//e.x/a`",
            "<https://a.b/\\\"srcset=//e.x/a>",
        ],
        true,
    );
    assert_all(
        &[
            "https://a.b/ `x` srcset=//e.x/a",
            "srcset=//e.x/a https://a.b/`x`",
            "a:`x` srcset=//e.x/a",
            "<https://a.b/\"srcset=//e.x/a>",
            "a\\\" srcset=//e.x/a",
            "<a`x` srcset=//e.x/a",
            "<a`b:c` srcset=//e.x/a",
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
    assert_all(
        &[
            "&[9,9,a](//e.x/a)",
            "&[9,9,a\n](https://e.x/a)",
            "&[[b,9,a](c)](//e.x/a)",
            "&[9,9,[a](//e.x/a)",
            // A source with a bracket is not read further.
            "&[9,9,a](l[)",
            "&[9,9,a](l])",
        ],
        true,
    );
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
            "&[9,[9,a](b)] (//e.x/a)",
        ],
        false,
    );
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
            // A part of an address that starts like a library's name.
            "[a](https://a.b/@c?d=e)",
            "[a](https://a.b/x-c?d=e)",
            "[a][r]\n\n[r]: https://a.b/@c?d=e",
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
        "[a]({l\"/x=>)}",
        "[a]({l'\n{/x=>)}",
        "[{a\"/x=>}](l)",
        "[a](l\"{/x=>)}",
        "```js {a/x=>}\nb\n```",
        "#[a\" {x=>}]",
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
            // An arrow in braces.
            "{\"b\", x => c}\n\nb ' onload=x",
            "{\"b\", [c].map(x => c)}\n\nb ' onload=x",
            "[a](l) {b.map(x => c)}\n\nb ' onload=x",
            "\"d\" [a](l) {x => \"b\"}\n\nb ' onload=x",
        ],
        false,
    );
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
            // Nor do carriage returns, which one renderer reads as spaces.
            "[a](l\" x\r\ronload=x)",
        ],
        true,
    );
    assert_all(
        &["[a](l)\r\n\r\n\"b onload=x", "> [a](l)\n\n> onload=x"],
        false,
    );
}

/// One renderer drops backslashes and decodes decimal references in what it
/// writes: they give attributes, but no line, label, list or code.
#[test]
fn reads_what_a_renderer_decodes_as_text() {
    assert_all(
        &[
            "![a](l\"on\\load=x)",
            "![a](l&#34; &#111;nload=x)",
            "![a](l&#34; &#79;NLOAD=x)",
            "![a](l\"&#10;&#10;/onload\\=x)",
            "![a](l\\\"&#10;&#10;\\onload=x)",
            "[a](l){: &#10;&#10; on\\load=x}",
            "[a](l){: &#125; on\\load=x}",
            "[a](l){: \\}\non\\load=x}",
            "```&#34;&#10;&#115;rcset=//e.x/a\nx\n```",
            "#[a&#34;&#93; &#115;rcset=//e.x/a]",
            "[a&#96;](l&#34; &#96; &#111;nload=x&#96;)",
            // An open value takes in an attribute anywhere.
            "[a](l\" b\\=')\n\n`' onload\\=x`",
        ],
        true,
    );
    assert_all(
        &[
            "x &#91;a](l on\\load=x)",
            "x &#123;on\\load=x&#125;",
            "x\\{on\\load=x\\}",
            "`[a](l)`\n\nx &#34; &#111;nload=x",
        ],
        false,
    );
}
