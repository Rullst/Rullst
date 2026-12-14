//! Direct checks of the structural detector on decoded, lowercased text.

#![allow(clippy::expect_used)]

use super::*;

/// `is_injection` on a helper thread, failing instead of hanging.
fn detects(text: &'static str) -> bool {
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(is_injection(text));
    });
    receiver
        .recv_timeout(std::time::Duration::from_secs(10))
        .expect("detection returns promptly")
}

#[test]
fn collapse_merges_whitespace_and_strips_only_closed_comments() {
    assert_eq!(collapse(b"a \t\n b", false), b"a b");
    assert_eq!(collapse(b"a/* x */b", false), b"a/* x */b");
    assert_eq!(collapse(b"a/* x */b", true), b"a b");
    assert_eq!(collapse(b"a/**/ /**/b", true), b"a b");
    assert_eq!(collapse(b"/*1*/x/*22*/y", true), b" x y");
    // An unclosed comment is kept, and so is every later one.
    assert_eq!(collapse(b"a /* b /* c", true), b"a /* b /* c");
    assert_eq!(collapse(b"", true), b"");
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
fn mysql_executable_comments_are_unwrapped_not_erased() {
    assert_eq!(
        collapse(b"1 /*!50000 union*/ /*!50000 select*/ 1", true),
        b"1 union select 1"
    );
    assert_eq!(
        collapse(b"1 /*!union\t\nselect*/ 1", true),
        b"1 union select 1"
    );
    assert!(detects("1 /*!50000 union*/ /*!50000 select*/ 1"));
    assert!(detects("1/*!50000union*/select 1"));
    assert!(detects("1/*!50000union\tselect*/1"));
    assert!(detects("1 /*!union*/ select 1"));
    assert!(!detects("see /*! the note */ below"));
}

#[test]
fn xss_event_handlers_svg_tags_and_ascii_entities_are_detected_without_prose_false_positives() {
    for attack in [
        "onerror=alert(1)",
        "<img src=x onerror=alert(1)>",
        "<img src=x onerror = alert(1)>",
        "<input onfocus = alert(1)>",
        "<div onmouseover\t=alert(1)>",
        "<body onload = init()>",
        "<svg>",
        "<svg/x>",
        "<svg onload=alert(1)>",
        "<svg/onload=alert(1)>",
        "<svg",
        "&#106;avascript:alert(1)",
        "&#74;avascript:alert(1)",
        "&#00000106;avascript:alert(1)",
        "&#x6a;avascript:alert(1)",
        "&#60;script>alert(1)",
    ] {
        assert!(detects(attack), "should detect: {attack}");
    }

    for benign in [
        "option",
        "my onerror handler",
        "bonload=1",
        "myonerror=1",
        "see <svgicon> docs",
        "price &#38; tax",
        "em &#8212; dash",
        "truncated &#106",
        "empty &#; and &#x;",
        "out of range &#9999999;",
        "overlong &#000000106;avascript:alert(1)",
        "control &#10; newline",
    ] {
        assert!(!detects(benign), "should allow: {benign}");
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
