//! The byte scan never misses a body the maskers would change, and the fast
//! paths return exactly what the character maskers return.

use super::super::may_need_masking as may_need_masking_for;
use super::super::{mask_json_strings, mask_pii, mask_pii_chars, mask_text};
use super::*;
use proptest::prelude::*;

const TEXT: &str = "text/html";
const JSON: &str = "application/json";

fn plain(text: &str) -> bool {
    may_need_masking(text, false)
}

#[test]
fn card_runs_follow_the_masking_run_rules() {
    assert!(!plain("123456789012"));
    assert!(plain("1234567890123"));
    assert!(plain("4111 1111 1111 1111"));
    assert!(plain("4111-1111-1111-1111"));
    assert!(plain("1 2 3 4 5 6 7 8 9 0 1 2 3"));
    assert!(plain("123456--7890123"));
    assert!(plain("123456 -7890123"));
    // A third separator, or any other byte, ends the run.
    assert!(!plain("123456---7890123"));
    assert!(!plain("123456 - 7890123"));
    assert!(!plain("123456   7890123"));
    assert!(!plain("123456x7890123"));
    assert!(!plain("123456é7890123"));
    // Separators before the first digit do not shorten the next run.
    assert!(plain("   1234567890123"));
}

#[test]
fn a_card_run_is_found_at_every_offset() {
    for prefix in 0..40 {
        for suffix in [0, 1, 12, 13, 30] {
            let around = |run: &str| format!("{}{run}{}", "x".repeat(prefix), "y".repeat(suffix));
            assert!(plain(&around("1234567890123")), "{prefix} {suffix}");
            assert!(plain(&around("4111 1111-1111  1")), "{prefix} {suffix}");
            assert!(!plain(&around("123456789012")), "{prefix} {suffix}");
            // A long stretch of spaces and short digit runs holds no card.
            assert!(
                !plain(&around("                  12 34 ---   5678")),
                "{prefix} {suffix}"
            );
        }
    }
    // A stretch read in full does not hide a card in the next one.
    assert!(plain("12345 x 1234567890123"));
    assert!(plain(&format!("{}x1234567890123", " ".repeat(30))));
}

#[test]
fn only_an_at_sign_that_could_start_an_address_counts() {
    for clean in [
        "<button @click.prevent=\"open = true\">",
        "@media (min-width: 640px) {}",
        " @x.com",
        "a@example.com",
        "(x@example.com",
        "ab@x.c",
        "ab@.bc",
        "ab@abcdefg",
        "ab@exa_mple.com",
        "ab@logo.png",
        "logo@2x.png",
        "htmx.org@2.0.4",
        "ab@",
        "ab@example.",
    ] {
        assert!(!plain(clean), "{clean}");
    }
    for candidate in [
        "ab@example.com",
        "ab@a.bc",
        "ab@ex-ample.com",
        "a.@example.com",
        "x_@example.com",
        "x%@example.com",
        "x+@example.com",
        "x-@example.com",
        "x9@example.com",
        "ab@exämple.com",
        "ab@example.com—",
        "çã@example.com",
        "ab@xn--p1ai.xn--p1ai",
    ] {
        assert!(plain(candidate), "{candidate}");
    }
}

#[test]
fn json_unicode_escapes_count_only_for_json() {
    let escaped = r#"{"to":"ab\u0040example.com"}"#;
    assert!(!plain(escaped));
    assert!(may_need_masking(escaped, true));
    assert!(!may_need_masking(r#"{"line":"a\nb\\c"}"#, true));
    assert_eq!(
        mask_json_strings(escaped),
        r#"{"to":"a*\u0040example.com"}"#
    );
}

#[test]
fn the_media_type_selects_the_json_rules() {
    assert!(!may_need_masking_for(TEXT, "<p>Hello</p>"));
    assert!(!may_need_masking_for(TEXT, "ab\\u0040example.com"));
    assert!(may_need_masking_for(
        JSON,
        r#"{"to":"ab\u0040example.com"}"#
    ));
    assert!(may_need_masking_for(TEXT, "ab@example.com"));
}

#[test]
fn the_fast_paths_keep_the_maskers_output() {
    let html = "<p>Pedido 2026-12-21, total R$ 150,00</p>".repeat(64);
    let json = r#"{"id":1734000000000,"email":"ab@example.com","card":"4111 1111 1111 1111"}"#;
    for (media_type, text) in [
        (TEXT, html.as_str()),
        (TEXT, "contact: maria@example.com"),
        (JSON, json),
        (JSON, r#"{"id":173400000000}"#),
        (TEXT, "alice@example.com 4242424242424242"),
    ] {
        assert_eq!(
            !may_need_masking(text, media_type == JSON),
            mask_text(media_type, text) == text,
            "{text}"
        );
    }
    assert_eq!(mask_pii(&html), html);
    assert_eq!(mask_pii("ab@example.com"), "a*@example.com");
}

/// Pieces that build card numbers, addresses, JSON escapes and their near
/// misses when joined at random.
const TOKENS: [&str; 34] = [
    "4111", "1111", "42", "0", "7", " ", "  ", "-", "--", "@", "ab", "x", "é", "ñ", "٣", "—",
    "example", ".", ".com", ".png", ".c", "xn--p1ai", "_", "%", "+", "\"", "\\", "\\u0040",
    "\\u0031", "\\n", "{", "}", ":", "\n",
];

fn text() -> impl Strategy<Value = String> {
    proptest::collection::vec(proptest::sample::select(TOKENS.as_slice()), 0..48)
        .prop_map(|tokens| tokens.concat())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4096))]

    #[test]
    fn a_body_the_scan_clears_is_never_masked(text in text()) {
        if !may_need_masking(&text, false) {
            prop_assert_eq!(mask_pii_chars(&text), text.clone());
        }
        if !may_need_masking(&text, true) {
            prop_assert_eq!(mask_json_strings(&text), text.clone());
        }
        prop_assert_eq!(mask_pii(&text), mask_pii_chars(&text));
    }
}
