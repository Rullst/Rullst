//! Numeric character references: which ones decode, and how much they consume.

#![allow(clippy::unwrap_used)]

use super::*;

fn decoded(text: &str) -> String {
    String::from_utf8(decode_ascii_html_entities(
        text.as_bytes(),
        Whitespace::Decode,
    ))
    .unwrap()
}

#[test]
fn printable_ascii_references_decode_to_lowercase() {
    for (text, expected) in [
        ("&#106;avascript:", "javascript:"),
        ("&#74;avascript:", "javascript:"),
        ("&#x6a;avascript:", "javascript:"),
        ("&#x4a;avascript:", "javascript:"),
        ("a&#60;b&#62;c", "a<b>c"),
        ("&#x3c;script&#x3e;", "<script>"),
        // The first and the last printable characters.
        ("[&#32;]", "[ ]"),
        ("[&#x20;]", "[ ]"),
        ("[&#126;]", "[~]"),
        ("[&#x7e;]", "[~]"),
        ("&#39;&#39;", "''"),
    ] {
        assert_eq!(decoded(text), expected, "{text}");
    }
}

#[test]
fn references_to_whitespace_decode_to_it() {
    for (text, expected) in [
        ("[&#9;]", "[\t]"),
        ("[&#10;]", "[\n]"),
        ("[&#11;]", "[\u{b}]"),
        ("[&#x0b;]", "[\u{b}]"),
        ("[&#x0C]", "[\u{c}]"),
        ("[&#0013;]", "[\r]"),
        ("[&tab;]", "[\t]"),
        ("[&newline;]", "[\n]"),
    ] {
        assert_eq!(decoded(&text.to_lowercase()), expected, "{text}");
        assert!(has_reference(text.to_lowercase().as_bytes()), "{text}");
    }
    for text in ["", "a & b", "&tab", "&amp;", "tab;", "&"] {
        assert!(!has_reference(text.as_bytes()), "{text}");
    }
    assert!(has_reference(b"& &amp; &#65;"));
}

#[test]
fn references_to_whitespace_are_kept_on_demand() {
    let kept = |text: &[u8]| decode_ascii_html_entities(text, Whitespace::Keep);
    assert_eq!(kept(b"&tab;&#97;&newline;&#9;"), b"&tab;a&newline;&#9;");
    // A space is a printable character.
    assert_eq!(kept(b"&#x0d;&#31;&#32;&#x41"), b"&#x0d;&#31; a");
}

#[test]
fn leading_zeros_and_a_missing_semicolon_decode_as_in_a_browser() {
    for (text, expected) in [
        ("&#0106;a", "ja"),
        ("&#000000106;avascript:", "javascript:"),
        ("&#0000000000000000000106;a", "ja"),
        ("&#x06a;a", "ja"),
        ("&#x000000006a;a", "ja"),
        // Without `;` the reference ends at the first byte that is no digit.
        ("&#60script>", "<script>"),
        ("&#106avascript:", "javascript:"),
        ("&#x3cscript>", "<script>"),
        ("&#x3c script", "< script"),
        ("truncated &#106", "truncated j"),
        ("price &#38", "price &"),
        ("&#60&#60;", "<<"),
        // Only one `;` belongs to the reference.
        ("&#60;;", "<;"),
    ] {
        assert_eq!(decoded(text), expected, "{text}");
    }
}

#[test]
fn other_references_and_text_are_copied_unchanged() {
    for text in [
        "",
        "plain text & more",
        "&#;",
        "&#x;",
        "&#0;",
        "&#000;",
        "&#x00;",
        "&#31;",
        "&#x1f;",
        "&#8;",
        "&#14;",
        "&#x0e;",
        "&tab",
        "&tabs;",
        "&newlines;",
        "&#127;",
        "&#x7f;",
        "&#128;",
        "&#8212;",
        "&#9999999;",
        // A digit run longer than a printable character's names another one.
        "&#1060;",
        "&#1061",
        "&#x6aa;",
        "&#x06aa",
        "&#x3c0;",
        "&# 60;",
        "&#-60;",
        "&#+60;",
        "&60;",
        "#60;",
        "&#",
        "&#x",
        "&",
        "caf\u{e9} &#\u{e9};",
    ] {
        assert_eq!(decoded(text), text, "{text}");
    }
    // `&#38;` is `&`: what follows it is not read as a second reference.
    assert_eq!(decoded("&#38;#60;"), "&#60;");
}

#[test]
fn a_reference_reports_how_many_bytes_it_spans() {
    assert_eq!(parse_ascii_entity(b"&#106;x"), Some((b'j', 6)));
    assert_eq!(parse_ascii_entity(b"&#106x"), Some((b'j', 5)));
    assert_eq!(parse_ascii_entity(b"&#00106;x"), Some((b'j', 8)));
    assert_eq!(parse_ascii_entity(b"&#x6a;x"), Some((b'j', 6)));
    assert_eq!(parse_ascii_entity(b"&#x006a"), Some((b'j', 7)));
    assert_eq!(parse_ascii_entity(b"&#x4A;"), Some((b'j', 6)));
    assert_eq!(parse_ascii_entity(b"&#999;"), None);
    assert_eq!(parse_ascii_entity(b"&#xff;"), None);
    assert_eq!(parse_ascii_entity(b"x&#106;"), None);
}
