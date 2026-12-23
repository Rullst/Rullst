//! Direct checks of the structural detector on decoded, lowercased text.

#![allow(clippy::expect_used)]

use super::*;

/// The 13.0.0 rules: what every test below that names no rule set checks,
/// so it holds under `[app] behavior = "13.1"` as well (see
/// `v13_0_reference_tests`).
fn is_injection(text: &str) -> bool {
    super::is_injection(text, Ruleset::V13_0, &Budget::of(text.len()))
}

/// `is_injection` with `rules` on a helper thread, failing instead of hanging.
fn detects_with(text: &'static str, rules: Ruleset) -> bool {
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(super::is_injection(text, rules, &Budget::of(text.len())));
    });
    receiver
        .recv_timeout(std::time::Duration::from_secs(10))
        .expect("detection returns promptly")
}

fn detects(text: &'static str) -> bool {
    detects_with(text, Ruleset::V13_0)
}

/// [`collapse`] with comments erased: the text and whether one was executable.
fn erase(text: &[u8]) -> (Vec<u8>, bool) {
    collapse(text, Comments::Erase, Ruleset::V13_0)
}

#[test]
fn collapse_merges_whitespace_and_strips_only_closed_comments() {
    assert_eq!(
        collapse(b"a \t\n b", Comments::Keep, Ruleset::V13_0).0,
        b"a b"
    );
    assert_eq!(
        collapse(b"a/* x */b /*!y*/", Comments::Keep, Ruleset::V13_0),
        (b"a/* x */b /*!y*/".to_vec(), false)
    );
    assert_eq!(erase(b"a/* x */b"), (b"a b".to_vec(), false));
    assert_eq!(erase(b"a/**/ /**/b").0, b"a b");
    assert_eq!(erase(b"/*1*/x/*22*/y").0, b" x y");
    // An unclosed comment is kept, and so is every later one.
    assert_eq!(erase(b"a /* b /* c").0, b"a /* b /* c");
    assert_eq!(erase(b"a /*! b /* c"), (b"a /*! b /* c".to_vec(), false));
    assert_eq!(erase(b"").0, b"");
}

#[test]
fn a_comment_starts_with_both_bytes_side_by_side() {
    for (text, found) in [
        ("a /* b", true),
        ("/*", true),
        ("a / * b", false),
        ("*/", false),
        ("", false),
    ] {
        assert_eq!(contains(text.as_bytes(), b"/*"), found, "{text:?}");
    }
}

#[test]
fn a_vertical_tab_is_whitespace_under_the_13_1_rules_only() {
    for comments in [Comments::Keep, Comments::Erase, Comments::Unwrap] {
        let text = b"a\x0b\x0bb \x0b/*!c\x0bd*/";
        let read = |rules| collapse(text, comments, rules).0;
        assert!(!read(Ruleset::V13_1).contains(&b'\x0b'));
        assert!(read(Ruleset::V13_1).starts_with(b"a b "));
        assert!(read(Ruleset::V13_0).starts_with(b"a\x0b\x0bb \x0b"));
    }
    assert!(needs_whitespace_collapse(b"a\x0bb", Ruleset::V13_1));
    assert!(!needs_whitespace_collapse(b"a\x0bb", Ruleset::V13_0));
}

#[test]
fn an_executable_comment_is_erased_and_reported_or_unwrapped() {
    // 13.0.0 erased it like any other comment.
    assert_eq!(erase(b"a/*!50000 b*/c"), (b"a c".to_vec(), true));
    assert_eq!(erase(b"a/*!*/c"), (b"a c".to_vec(), true));
    assert_eq!(erase(b"a/* ! */c"), (b"a c".to_vec(), false));
    assert_eq!(
        collapse(
            b"1 /*!50000 union*/ /*!50000 select*/ 1",
            Comments::Unwrap,
            Ruleset::V13_0
        ),
        (b"1 union select 1".to_vec(), true)
    );
    assert_eq!(
        collapse(
            b"1 /*!union\t\nselect*/ 1",
            Comments::Unwrap,
            Ruleset::V13_0
        )
        .0,
        b"1 union select 1"
    );
    // MariaDB's own form, with its longer versions.
    assert_eq!(
        collapse(
            b"1 /*m!100000 union*/ /*m!select*/ 1",
            Comments::Unwrap,
            Ruleset::V13_1
        ),
        (b"1 union select 1".to_vec(), true)
    );
    assert_eq!(erase(b"a/*m!50000 b*/c"), (b"a c".to_vec(), true));
    assert_eq!(erase(b"a/*mb*/c"), (b"a c".to_vec(), false));
    // An ordinary comment is erased in both modes.
    assert_eq!(
        collapse(b"a/* x */b/*!9c*/d", Comments::Unwrap, Ruleset::V13_0),
        (b"a b c d".to_vec(), true)
    );
    assert_eq!(
        collapse(b"a/* x */b", Comments::Unwrap, Ruleset::V13_0),
        (b"a b".to_vec(), false)
    );
}

#[test]
fn runs_end_where_the_predicate_stops() {
    assert_eq!(skip_spaces(b"a   b", 1), 4);
    assert_eq!(skip_spaces(b"ab", 1), 1);
    assert_eq!(skip_spaces(b"a  ", 1), 3);
    assert_eq!(skip_spaces(b"a", 5), 5);
    assert_eq!(run_end(b"x12y", 1, |byte| byte.is_ascii_digit()), 3);
}

#[test]
fn a_comment_that_hides_nothing_does_not_flag_prose() {
    assert!(!is_injection("see /* the note */ below"));
    assert!(is_injection("1 union/**/select password"));
}

#[test]
fn only_double_ampersand_and_dollar_parenthesis_start_a_command() {
    assert!(is_injection("x && cat /etc/passwd"));
    assert!(is_injection("&&id"));
    assert!(!is_injection("tom & cat"));
    assert!(!is_injection("a&cat=2"));
    assert!(is_injection("$(whoami)"));
    assert!(is_injection("x=$(id)"));
    assert!(!is_injection("$5 ls"));
    assert!(!is_injection("costs $ cat"));
}

#[test]
fn command_names_may_carry_a_version_but_not_more_letters() {
    assert!(is_injection("; python3 -c 1"));
    assert!(is_injection("| php8"));
    assert!(is_injection("; /usr/bin/curl x"));
    assert!(!is_injection("; catalog"));
    assert!(!is_injection("; python3x"));
}

#[test]
fn quote_breakouts_skip_spaces_and_closing_parentheses() {
    assert!(is_injection("x') or 1=1"));
    assert!(is_injection("x' ) ) or 'a'='a"));
    assert!(!is_injection("it's ) or so"));
}

#[test]
fn union_select_allows_parentheses_and_set_quantifiers() {
    assert!(is_injection("1 union (select 1"));
    assert!(is_injection("1 union all select 1"));
    assert!(is_injection("1 union  distinct ( select 1"));
    assert!(!is_injection("trade union selection"));
}

#[test]
fn underscores_and_non_ascii_bytes_keep_words_whole() {
    assert!(!detects("my_union select 1"));
    assert!(!detects("caf\u{e9}union select 1"));
    assert!(detects("1 union select 1"));
}

#[test]
fn chained_updates_need_a_table_identifier_before_set() {
    assert!(detects("x; update users set a=1"));
    assert!(detects("x; update app.users set a=1"));
    assert!(!detects("x; update (set a"));
    assert!(!detects("x; update"));
}

#[test]
fn chained_selects_need_columns_and_from() {
    assert!(detects("x; select 1"));
    assert!(detects("x; select a, b from users"));
    assert!(detects("x; select a,b,c from users"));
    assert!(!detects("x; select ,a from users"));
    assert!(!detects("x; select a, from users"));
    assert!(!detects("x; select a plan from the list"));
}

#[test]
fn declare_shutdown_and_exec_chain_a_statement() {
    assert!(detects("x; declare @v int"));
    assert!(!detects("x; declare victory"));
    assert!(detects("x; shutdown"));
    assert!(detects("x; exec xp_dirtree"));
}

#[test]
fn a_hash_after_a_quote_is_a_comment_only_after_a_word() {
    assert!(detects("admin'#"));
    assert!(!detects("'#fff"));
    assert!(!detects("color: '#fff'"));
}

#[test]
fn a_version_comment_between_keywords_is_still_a_separator() {
    // PostgreSQL, SQLite and SQL Server read `/*!x*/` as an ordinary comment;
    // MySQL skips `/*!99999 x*/` because the server is older than 9.99.99.
    for attack in [
        "1 union/*!x*/select 1,2",
        "1 union/*!99999 x*/select password from users",
        "1; drop/*!x*/table users",
        "1; delete/*!99999 x*/from users",
        "1; insert/*!1*/into users",
    ] {
        for rules in [Ruleset::V13_0, Ruleset::V13_1] {
            assert!(
                detects_with(attack, rules),
                "{rules:?} should detect: {attack}"
            );
        }
    }
}

#[test]
fn a_payload_inside_executable_comments_is_detected_by_the_13_1_rules_only() {
    for attack in [
        "1 /*!50000 union*/ /*!50000 select*/ 1",
        "1/*!50000union*/select 1",
        "1/*!50000union\tselect*/1",
        "1 /*!union*/ select 1",
    ] {
        assert!(
            detects_with(attack, Ruleset::V13_1),
            "should detect: {attack}"
        );
        assert!(
            !detects_with(attack, Ruleset::V13_0),
            "13.0.0 accepted: {attack}"
        );
    }
    for rules in [Ruleset::V13_0, Ruleset::V13_1] {
        assert!(!detects_with("see /*! the note */ below", rules));
        assert!(!detects_with("see /*!50000*/ below /*! union", rules));
    }
}

/// Text that the rules added in 13.1.0 refuse and 13.0.0 accepted.
const ADDED_IN_13_1: &[&str] = &[
    "<img src=x onerror = alert(1)>",
    "<input onfocus = alert(1)>",
    "<input onfocus=alert(1)>",
    "<div onmouseover\t=alert(1)>",
    "<body onload = init()>",
    "<svg>",
    "<svg/x>",
    "<svg",
    "&#106;avascript:alert(1)",
    "&#74;avascript:alert(1)",
    "&#00000106;avascript:alert(1)",
    "&#000000106;avascript:alert(1)",
    "&#x6a;avascript:alert(1)",
    "&#60;script>alert(1)",
    "&#60script>alert(1)",
    // Ordinary content with the same shapes.
    r#"<svg viewbox="0 0 24 24"><path d="m3 4h18"/></svg>"#,
    "wrap the icon in <svg> and set fill.",
    "reader.onload = function (e) { preview(e) }",
    "img.onerror = fallback",
    "window.onload = init",
    "<input onfocus={handlefocus} />",
    "use onmouseover=\"x\" only for tooltips",
    "price &#39; or &#39;1&#39;=&#39;1",
];

#[test]
fn the_rules_added_in_13_1_apply_only_under_that_rule_set() {
    for text in ADDED_IN_13_1 {
        assert!(
            detects_with(text, Ruleset::V13_1),
            "13.1 should detect: {text}"
        );
        assert!(
            !detects_with(text, Ruleset::V13_0),
            "13.0.0 accepted: {text}"
        );
    }
}

#[test]
fn event_handlers_refused_by_13_0_stay_refused_and_prose_passes_under_both() {
    for attack in [
        "onerror=alert(1)",
        "<img src=x onerror=alert(1)>",
        "<svg onload=alert(1)>",
        "<svg/onload=alert(1)>",
        // 13.0.0 matched `onload=` and `onerror=` anywhere, inside a word too.
        "bonload=1",
        "myonerror=1",
    ] {
        for rules in [Ruleset::V13_0, Ruleset::V13_1] {
            assert!(
                detects_with(attack, rules),
                "{rules:?} should detect: {attack}"
            );
        }
    }
    for benign in [
        "option",
        "my onerror handler",
        "bonload =1",
        "myonerror = 1",
        "monfocus=1",
        "xonmouseover = 1",
        "_onfocus=1",
        "caf\u{e9}onfocus=1",
        "onfocused=1",
        "onfocus",
        "on focus = 1",
        "see <svgicon> docs",
        "see <svg-icon> docs",
        "a < svg b",
        "price &#38; tax",
        "em &#8212; dash",
        "truncated &#106",
        "empty &#; and &#x;",
        "out of range &#9999999;",
        "control &#10; newline",
    ] {
        for rules in [Ruleset::V13_0, Ruleset::V13_1] {
            assert!(
                !detects_with(benign, rules),
                "{rules:?} should allow: {benign}"
            );
        }
    }
}

#[test]
fn quote_breakouts_accept_symbolic_operators_and_like() {
    assert!(detects("abcdefgh' || 1=1"));
    assert!(detects("abcdefgh' && 1=1"));
    assert!(detects("x' or name like 'a%'"));
    assert!(detects("x' or 1 --"));
    // The comparison must follow the operator within the window.
    assert!(!detects(
        "rock' or roll, and that is the whole story = done"
    ));
}

/// `&tab;` and `&#9;` may be a tab or stay as they are, so the text is judged as
/// both; it holds a reference to another character too.
#[test]
fn a_reference_to_whitespace_is_read_both_ways() {
    for text in [
        "1 &tab;drop&#32;table a",
        "1 &#9;drop&#32;table a",
        "1 union&tab;&#115;elect 1",
        "1 union&#9;&#115;elect 1",
        "in j&#97;vascript:&tab;x",
    ] {
        assert!(detects_with(text, Ruleset::V13_1), "{text}");
        assert!(!is_injection(text), "{text}");
    }
    for text in [
        "Tom &#38; Jerry",
        "Tom &tab; Jerry",
        "Tom&tab;&#38; Jerry",
        "learn javascript: the&tab;good parts",
    ] {
        assert!(!detects_with(text, Ruleset::V13_1), "{text}");
    }
}
