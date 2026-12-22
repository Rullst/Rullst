//! The forms of the delay and script-scheme signatures that only the 13.1
//! rules refuse, the ordinary text beside them that both rule sets pass, and
//! the edges of each helper.

#![allow(clippy::unwrap_used)]

use super::super::Ruleset;
use super::super::text::contains_malicious_pattern;
use super::*;

/// Refused under `behavior = "13.1"`, accepted by 13.0.0: the payload as it
/// arrives (percent-encoded or not), before decoding and lowercasing. A
/// `+` is a space once decoded, so these write it `%2b`.
const ADDED: &[&str] = &[
    "sleep (5)",
    "1 AND SLEEP (5)",
    "1 and sleep (5)-- ",
    "1 and sleep  (5)",
    "1 and sleep\t(5)",
    "1 and sleep\n(5)",
    "1 and sleep/**/(5)",
    "1 and sleep /**/ (5)",
    "1 and sleep/*x*/(5)",
    "1 and sleep%20(5)",
    "1 and sleep%2f%2a%2a%2f(5)",
    "sleep ( 5 )",
    "sleep (0.5)",
    "sleep (0x5)",
    "sleep ((select 5))",
    "sleep (if(1=1,5,0))",
    "sleep (if (1=1,5,0))",
    "sleep (case when 1=1 then 5 else 0 end)",
    "sleep (5-(if(1=1,0,5)))",
    "sleep (5 - (select 1))",
    "sleep (5%2b0)",
    "sleep (5%2B0)",
    "sleep (5 * 1)",
    "sleep (2%2b3*1)",
    "sleep (.5)",
    "sleep ('5')",
    "sleep (\"5\")",
    "x.sleep (5)",
    "dbms_lock.sleep (5)",
    "pg_sleep (5)",
    "pg_sleep/**/(5)",
    "pg_sleep_for('5 seconds')",
    "PG_SLEEP_FOR ('5 seconds')",
    "1; select pg_sleep_for('1 minute')",
    "pg_sleep_until('tomorrow')",
    "pg_sleep_until (now())",
    "java\tscript:alert(1)",
    "java\nscript:alert(1)",
    "java\rscript:alert(1)",
    "j\ta\tv\ta\ts\tc\tr\ti\tp\tt\t:alert(1)",
    "javascript\t:alert(1)",
    "java%09script:alert(1)",
    "java%0ascript:alert(1)",
    "<a href=\"java\tscript:alert(1)\">x</a>",
    "<a href=\"java&#9;script:alert(1)\">x</a>",
    "<a href=\"java&#09;script:alert(1)\">x</a>",
    "<a href=\"java&#x09;script:alert(1)\">x</a>",
    "<a href=\"java&#x0A;script:alert(1)\">x</a>",
    "<a href=\"java&#13script:alert(1)\">x</a>",
    "<a href=\"java&#0000010;script:alert(1)\">x</a>",
    "<a href=\"java&Tab;script:alert(1)\">x</a>",
    "<a href=\"java&NewLine;script:alert(1)\">x</a>",
    "<a href=\"&#106;ava&#9;script:alert(1)\">x</a>",
    "[x](java\tscript:alert(1))",
    "<a href=\"javascript&colon;alert(1)\">x</a>",
    "<a href=\"java\tscript&colon;alert(1)\">x</a>",
    "<a href=\"java&Tab;script&Colon;alert(1)\">x</a>",
    "<a href=\"&#106;avascript&colon;alert(1)\">x</a>",
];

/// Ordinary text that both rule sets pass, beside the forms above.
const PASSES: &[&str] = &[
    "Get enough sleep (7 to 9 hours a night)",
    "Get enough sleep (7-9 hours)",
    "Sleep (8 hours) matters",
    "Sleep (8+ hours) matters",
    "sleep (6-8)",
    "sleep (1/2)",
    "sleep (1/2 an hour)",
    "sleep (5%2bx)",
    "sleep (5%2b)",
    "sleep ('a')",
    "sleep ('5)",
    "sleep (.)",
    "sleep (if you can)",
    "sleep (case study)",
    "sleep (select one)",
    "sleep ()",
    "sleep (",
    "fell asleep (5)",
    "Asleep (5) at the wheel",
    "sleep(Duration::from_secs(1)) and sleep (well)",
    "std::thread::sleep(Duration::from_millis(10));",
    "tokio::time::sleep (Duration::from_secs(1)).await;",
    "the pg_sleep_for docs",
    "pg_sleeping (5)",
    "pg_sleep_forever(5)",
    "In JavaScript: use let",
    "Learn Java\nScript: closures",
    "Java and\nScript: two words",
    "java\tscripts: a list",
    "javas\tcript",
    "java\t\tscrip:",
    "java&#8;script:alert(1)",
    "java&#99;script:x",
    "java&#900;script:x",
    "java&tabs;script:x",
    "java&#xd0;script:x",
    "In Java\tScript: use let",
    "In JavaScript&colon; use let",
    "javascript&colon alert(1)",
    "javascript&colon",
    "java&colon;script",
    "typescript&colon; const x = 1",
];

#[test]
fn the_added_forms_refuse_only_under_the_13_1_rules() {
    for text in ADDED {
        assert!(
            contains_malicious_pattern(text, Ruleset::V13_1),
            "13.1 should refuse: {text:?}"
        );
        assert!(
            !contains_malicious_pattern(text, Ruleset::V13_0),
            "13.0.0 accepted: {text:?}"
        );
    }
}

#[test]
fn ordinary_text_beside_them_passes_under_both() {
    for text in PASSES {
        for rules in [Ruleset::V13_0, Ruleset::V13_1] {
            assert!(
                !contains_malicious_pattern(text, rules),
                "{rules:?} should pass: {text:?}"
            );
        }
    }
}

#[test]
fn the_spaced_sleep_call_needs_a_delay_argument_and_a_word_start() {
    let call = |text: &str, at: usize| spaced_sleep_call(text.as_bytes(), at);
    assert!(call("sleep (5)", 0));
    assert!(call("x sleep (5)", 2));
    assert!(call("_sleep (5)", 1));
    assert!(call("1sleep (5)", 1));
    assert!(!call("asleep (5)", 1));
    assert!(!call("\u{e9}sleep (5)", 2));
    assert!(!call("sleep(5)", 0));
    assert!(!call("sleep (5", 0));
    assert!(!call("sleep (5 h)", 0));
    assert!(call("sleep (5 )", 0));
    assert!(call("sleep ( 5)", 0));
    assert!(!call("sleep (  5)", 0));
    assert!(!call("sleep (x)", 0));
    assert!(!call("sleep (if)", 0));
    assert!(!call("sleep (case)", 0));
    assert!(call("sleep (12.5)", 0));
    assert!(call("sleep (0x1f)", 0));
    assert!(call("sleep (.5)", 0));
    assert!(!call("sleep (.x)", 0));
    assert!(call("sleep ('5')", 0));
    assert!(call("sleep (\"5\" )", 0));
    assert!(!call("sleep ('5\")", 0));
    assert!(!call("sleep (\"5)", 0));
    assert!(call("sleep (5-(", 0));
    assert!(call("sleep (5 /(", 0));
    assert!(call("sleep (5* (", 0));
    assert!(call("sleep (5+0)", 0));
    assert!(call("sleep (5*1 )", 0));
    assert!(call("sleep (5 + 0 * 2)", 0));
    assert!(!call("sleep (5-0)", 0));
    assert!(!call("sleep (5/2)", 0));
    assert!(!call("sleep (5+0", 0));
    assert!(!call("sleep (5+ x)", 0));
    assert!(!call("sleep (5+0 h)", 0));
    assert!(!call("sleep (5%0)", 0));
    assert!(!call("leep (5)", 0));
    assert!(!call("sleep (5)", 9));
}

#[test]
fn the_postgresql_delays_need_their_parenthesis() {
    for text in [
        "pg_sleep(1)",
        "pg_sleep (1)",
        "pg_sleep_for(1)",
        "pg_sleep_for (1)",
        "pg_sleep_until(1)",
        "pg_sleep_until (1)",
    ] {
        assert!(pg_sleep_call(text.as_bytes()), "{text}");
    }
    for text in [
        "pg_sleep",
        "pg_sleep  (1)",
        "pg_sleep_for",
        "pg_sleep_f(1)",
        "pg_sleep_until x",
        "pg_sleepy(1)",
        "pg_sl(1)",
        "x pg_sleep(1)",
    ] {
        assert!(!pg_sleep_call(text.as_bytes()), "{text}");
    }
}

#[test]
fn a_url_ignores_tabs_and_line_breaks_in_any_spelling() {
    for (text, length) in [
        ("\tx", 1),
        ("\nx", 1),
        ("\rx", 1),
        ("&tab;x", 5),
        ("&newline;x", 9),
        ("&#9x", 3),
        ("&#9;x", 4),
        ("&#09;x", 5),
        ("&#10;", 5),
        ("&#13;", 5),
        ("&#x9;", 5),
        ("&#xa;", 5),
        ("&#x0d", 5),
        ("&#0000009;", 10),
    ] {
        assert_eq!(url_ignored_at(text.as_bytes()), Some(length), "{text:?}");
    }
    for text in [
        "",
        " x",
        "x",
        "&",
        "&#",
        "&#x",
        "&#;",
        "&#8;",
        "&#11;",
        "&#12;",
        "&#90;",
        "&#100;",
        "&#xb;",
        "&tab",
        "&newlines",
        "&#999;",
    ] {
        assert_eq!(url_ignored_at(text.as_bytes()), None, "{text:?}");
    }
}

#[test]
fn a_broken_scheme_is_judged_in_its_context() {
    let broken = |text: &str| broken_script_scheme(text.as_bytes());
    assert!(broken("java\tscript:x"));
    assert!(broken("x=java\nscript: y"));
    assert!(broken("jav&tab;ascript:x"));
    // Unbroken: the 13.0 signature's business, not this one's.
    assert!(!broken("javascript:x"));
    // A sentence keeps its context once the break is taken out.
    assert!(!broken("learn java\nscript: closures"));
    assert!(broken("learn java\nscript:alert(1)"));
    assert!(!broken("learn java\tscript:"));
    assert!(broken("a java\tscript:x"));
    // Each scheme is judged on its own.
    assert!(broken("learn java\nscript: and x=java\tscript:y"));
    assert!(broken("x=java\tscript:y and learn java\nscript: z"));
    assert!(!broken("learn java\nscript: and java\tscript: too"));
    assert!(!broken("java\tscrip"));
    assert!(!broken("j"));
    assert!(!broken(""));
    assert_eq!(broken_scheme_end(b"java\tscript:x", 0), Some(12));
    assert_eq!(broken_scheme_end(b"xjava\tscript:", 1), Some(13));
    assert_eq!(broken_scheme_end(b"\tjavascript:", 0), None);
    assert_eq!(broken_scheme_end(b"javascript:", 0), None);
}

#[test]
fn the_scan_flags_a_scheme_that_spaces_or_references_may_split() {
    let split = |text: &str| split_scheme_at(text.as_bytes(), 0);
    assert!(split("java script:"));
    assert!(split("j a v a s c r i p t :"));
    assert!(split("java&#9;script:"));
    assert!(split("java &tab; script:"));
    assert!(!split("javascript:"));
    assert!(!split("java-script:"));
    assert!(!split("java script"));
    assert!(!split("xjava script:"));
}

/// `unit` repeated to about `size` bytes.
fn repeated(unit: &str, size: usize) -> String {
    unit.repeat(size / unit.len())
}

#[test]
fn many_broken_schemes_in_sentences_cost_one_pass() {
    // Judging each scheme on a copy of the whole text cost time in the
    // square of the length: about 3 s for 256 KiB in an optimized build.
    // In place, the debug build of these checks takes milliseconds.
    let bound = std::time::Duration::from_secs(2);
    for unit in [
        "a java\tscript: ",
        "a java&#9;script: ",
        "a java&tab;script: ",
        "a java&#x0a;script: ",
    ] {
        let text = repeated(unit, 256 * 1024);
        let start = std::time::Instant::now();
        assert!(!broken_script_scheme(text.as_bytes()), "{unit:?}");
        assert!(start.elapsed() < bound, "{unit:?}: {:?}", start.elapsed());
    }
    let body = repeated("a java\tscript: ", 256 * 1024);
    let start = std::time::Instant::now();
    assert!(!contains_malicious_pattern(&body, Ruleset::V13_1));
    assert!(
        start.elapsed() < std::time::Duration::from_secs(10),
        "{:?}",
        start.elapsed()
    );
}
