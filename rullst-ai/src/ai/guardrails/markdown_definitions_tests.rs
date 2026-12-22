//! The definition readings against what each renderer's own step leaves.
//! The expected texts were produced by those steps (the renderers' code,
//! with their code and HTML hashing turned off).

use super::*;

fn removed(reading: Result<Option<String>, Unclear>) -> Option<String> {
    reading.expect("readable")
}

#[test]
fn every_expression_builds() {
    assert!(MAIN.is_some() && DATA.is_some());
    assert_eq!(removed(repeated("[l]: /u\nx")), Some("x\n\n".to_string()));
    assert_eq!(removed(lenient("[l]: /u\nx")), Some("x\n\n".to_string()));
    assert_eq!(removed(in_lists("[l]: /u\nx")), Some("\nx".to_string()));
}

#[test]
fn a_title_after_blank_lines_is_given_back_joined_to_the_next_line() {
    assert_eq!(
        returning_titles("[l]: /u\n\n\"!\"\n[a](x)\n[l]"),
        Ok(vec!["\n\n\n![a](x)\n[l]\n\n".to_string()])
    );
    assert_eq!(
        returning_titles("[l]: <u> 't'\n\n(x)\ny [l]"),
        Ok(vec!["\n\n(x)\ny [l]\n\n".to_string()])
    );
    // Dimensions, and a title on the definition's line, go with it.
    assert_eq!(
        returning_titles("[l]: /u =10x10 \"t\"\n[l]"),
        Ok(vec!["\n\n[l]\n\n".to_string()])
    );
}

#[test]
fn an_unused_definition_is_kept_when_it_holds_an_exclamation_mark() {
    // `zq` occurs once and holds a `!`; `l` is used.
    assert_eq!(
        returning_titles("[zq]: ![a]\n[l]: /l!\n[r]\n[l]"),
        Ok(vec![
            "\n\n[r]\n[l]\n\n".to_string(),
            "\n\n[zq]: ![a]\n[r]\n[l]\n\n".to_string(),
        ])
    );
    // Nothing removed: no reading.
    assert_eq!(
        returning_titles("[zq]: ![a]\nx"),
        Ok(vec!["\n\nx\n\n".to_string()])
    );
    assert_eq!(returning_titles("x [l] y"), Ok(Vec::new()));
}

#[test]
fn definitions_without_an_exclamation_mark_go_in_every_reading() {
    // Removed, the one kept as unused, then (the same) without those
    // holding a `!`.
    assert_eq!(
        returning_titles("[a]: /u\n[zq]: ![b]\nx"),
        Ok(vec![
            "\n\nx\n\n".to_string(),
            "\n\n[zq]: ![b]\nx\n\n".to_string(),
        ])
    );
    // A used definition holding a `!` stays in the last reading.
    assert_eq!(
        returning_titles("[a]: /u\n[l]: /l!\n[l]\nx"),
        Ok(vec![
            "\n\n[l]\nx\n\n".to_string(),
            "\n\n[l]: /l!\n[l]\nx\n\n".to_string(),
        ])
    );
}

#[test]
fn a_data_definition_ends_before_the_next_definition() {
    assert_eq!(
        returning_titles("[l]: data:a/b;base64,qq\n[x] y"),
        Ok(vec!["\n\n\n[x] y\n\n".to_string()])
    );
    assert_eq!(
        returning_titles("[l]: data:a/b;base64,qq\n[m]: /v\n[l] [m]"),
        Ok(vec!["\n\n\n[l] [m]\n\n".to_string()])
    );
}

#[test]
fn a_line_starts_after_a_line_or_paragraph_separator_in_one_reading() {
    assert_eq!(
        returning_titles("x\u{2028}[l]: /u\n[l]"),
        Ok(vec!["\n\nx\u{2028}[l]\n\n".to_string()])
    );
    assert_eq!(removed(repeated("x\u{2028}[l]: /u\n[l]")), None);
    assert_eq!(removed(lenient("x\u{2028}[l]: /u\n[l]")), None);
}

#[test]
fn labels_are_counted_without_overlap_and_within_a_bound() {
    assert!(occurs_twice("ab ab", "ab"));
    assert!(occurs_twice("aaaa", "aa"));
    assert!(!occurs_twice("aaa", "aa"));
    assert!(!occurs_twice("ab", "ab"));
    let marked = |count: usize| {
        (0..count)
            .map(|index| format!("[z{index}]: /u!\n"))
            .collect::<String>()
    };
    assert!(returning_titles(&marked(MAX_COUNTED_LABELS)).is_ok());
    assert_eq!(
        returning_titles(&marked(MAX_COUNTED_LABELS + 1)),
        Err(Unclear)
    );
}

#[test]
fn tabs_expand_as_the_converter_expands_them() {
    for (text, expanded) in [
        ("a\tb", "a    b"),
        ("ab\tc\td", "ab    c   d"),
        ("$\t$\tx", "$    $  x"),
        ("\t\tx", "        x"),
        ("a\tb\nc\td", "a    b\nc    d"),
        ("x\t\ty\tz", "x        y   z"),
        ("\u{a8}\tq\tr", "\u{a8}    q   r"),
        ("\u{1f600}\tq\tr", "\u{1f600}    q   r"),
        ("a\tb\u{2028}c\td", "a    b\u{2028}c    d"),
    ] {
        assert_eq!(detab(text), expanded, "{text:?}");
    }
}

#[test]
fn lines_of_spaces_and_tabs_are_emptied_at_each_line_end() {
    assert_eq!(
        emptied(
            "a\n \t\nb\u{2028}  \u{2029}c",
            &['\n', '\u{2028}', '\u{2029}']
        ),
        "a\n\nb\u{2028}\u{2029}c"
    );
    assert_eq!(emptied("a\n \u{2028} ", &['\n']), "a\n \u{2028} ");
    assert_eq!(prepared("a\r\n \r\tb\r"), "a\n\n\tb\n");
}

#[test]
fn the_repeated_removal_finds_a_definition_an_earlier_removal_made() {
    // Removing `[m]` makes `[l]:` and `w` one definition.
    assert_eq!(
        removed(repeated("![a] x\n[l]:\n[m]: /u\nw\n\n[c](u)")),
        Some("![a] x\n[c](u)\n\n".to_string())
    );
    assert_eq!(
        removed(repeated("   [l]: /u\nx")),
        Some("x\n\n".to_string())
    );
    assert_eq!(removed(repeated("    [l]: /u\nx")), None);
    // The line feeds after a definition run on over the empty lines after
    // the lines it reads.
    assert_eq!(
        removed(repeated("[l]: /u\n\n\n\n\nx")),
        Some("x\n\n".to_string())
    );
    assert_eq!(
        removed(repeated("x\n[l]: /u\n\n\n\n")),
        Some("x\n".to_string())
    );
    // At the end of the text the expression ends it.
    assert_eq!(removed(repeated("x\n[l]: /u")), Some("x\n".to_string()));
    assert_eq!(removed(repeated("[l]: /u =10x10 \"t\"\n[l]")), None);
}

#[test]
fn the_repeated_removal_is_bounded() {
    // A long line that starts like a definition, read again after each of
    // the removals after it.
    let text = format!("[x]: {}\n{}", "y ".repeat(40_000), "[l]: /u\n".repeat(200));
    assert_eq!(repeated(&text), Err(Unclear));
    let text = format!("[x]: {}\n{}", "y ".repeat(400), "[l]: /u\n".repeat(200));
    assert_eq!(
        removed(repeated(&text)),
        Some(format!("[x]: {}\n", "y ".repeat(400)))
    );
}

#[test]
fn the_lenient_removal_takes_destinations_with_spaces() {
    assert_eq!(
        removed(lenient("[l]: a b \"t\"\nx")),
        Some("x\n\n".to_string())
    );
    assert_eq!(
        removed(lenient("[l]: a b\n\"t\"\nx")),
        Some("x\n\n".to_string())
    );
    assert_eq!(
        removed(lenient("![a] x\n[l]:\n[m]: /u\nw\n\n[c](u)")),
        Some("![a] x\nw\n\n[c](u)\n\n".to_string())
    );
    // With a tab, line separators split lines; without one, the
    // destination runs on over them.
    assert_eq!(
        removed(lenient("[l]: /u\t\u{85}x")),
        Some("x\n\n".to_string())
    );
    assert_eq!(removed(lenient("[l]: /u \u{85}x")), Some(String::new()));
}

#[test]
fn the_list_removal_takes_abbreviations_and_empty_labels() {
    assert_eq!(removed(in_lists("*[html]: x\ny")), Some("\ny".to_string()));
    assert_eq!(removed(in_lists("*[h]:\nz\ny")), Some("\ny".to_string()));
    assert_eq!(removed(in_lists("*[]: x\ny")), None);
    assert_eq!(removed(in_lists("*[h]: \u{1c}\ny")), None);
    assert_eq!(removed(in_lists("[]: /u\ny")), Some("\ny".to_string()));
    assert_eq!(
        removed(in_lists("![a] x\n[l]:\n[m]: /u\nw\n\n[c](u)")),
        Some("![a] x\n[l]:\n\nw\n\n[c](u)".to_string())
    );
}

#[test]
fn only_a_line_that_starts_a_label_followed_by_a_colon_is_read_again() {
    assert!(definitions_loop::may_start("   [l]: x"));
    assert!(definitions_loop::may_start("[l [m]: x"));
    for line in ["    [l]: x", "x [l]: y", "[l] x", "[l]x:", ""] {
        assert!(!definitions_loop::may_start(line), "{line:?}");
    }
}
