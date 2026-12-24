//! Calls whose name and parenthesis a separator or quotes keep apart, and the
//! prose beside them.

#![allow(clippy::unwrap_used)]

use super::super::Ruleset;
use super::super::budget::refused_as_read;
use super::super::separators::Dialect;
use super::super::separators::READ;
use super::super::text::contains_malicious_pattern;
use super::*;

/// What the 13.1 rules add.
const ADDED: &[&str] = &[
    "benchmark (1000000,md5(1))",
    "1 and BENCHMARK (1000000, MD5(1))",
    "benchmark/**/(1000000,md5(1))",
    "benchmark\n(1e9,1)",
    "benchmark (0xfffffff,(select 1))",
    "benchmark (1000*1000,1)",
    "benchmark (1000 * 1000, rand())",
    "benchmark (1000*(5),1)",
    "benchmark ((1000000),1)",
    "benchmark ('1000000','x')",
    "benchmark (1000000,@a)",
    "benchmark (1000000,1%2b1)",
    "sleep%0b(5)",
    "sleep%0b(%0b5%0b)",
    "sleep\u{b}(5)",
    "pg_sleep%0b(5)",
    "benchmark%0b(1000000,md5(1))",
    "1 union%0bselect 1",
    "sleep-- x%0a(5)",
    "sleep--%0a(5)",
    "sleep#%0a(5)",
    "sleep # x%0a # y%0a (5)",
    "sleep(\n-- x\n5)%20and sleep#%0a(5)",
    "pg_sleep-- x%0a(5)",
    "pg_sleep-- x%0d(5)",
    "benchmark-- x%0a(1000000,md5(1))",
    "sleep/*/**/*/(5)",
    "sleep/*a/*b*/c/*d*/e*/(5)",
    "pg_sleep/*/**/*/(5)",
    "pg_sleep/* /* */ */ (5)",
    "sleep/*x*/-- y%0a/*z*/ (5)",
    "sleep (/*/**/*/5)",
    "sleep (5-- x%0a)",
    "`sleep`(5)",
    "`sleep` (5)",
    "1 and `sleep`/**/(5)",
    "\"pg_sleep\"(5)",
    "pg_catalog.\"pg_sleep\"(5)",
    "\"pg_sleep_for\"('5 seconds')",
    "\"pg_sleep_until\"(now())",
    "\"pg_sleep_for\"(interval '5 seconds')",
    "\"pg_sleep_until\"(clock_timestamp())",
    "`benchmark`(1000000,md5(1))",
    "`load_file`('/etc/hosts')",
    "load_file ('/etc/hosts')",
    "load_file/**/(0x2f6574632f686f737473)",
    "load_file (char(47))",
    "load_file#%0a((select 1))",
    // Arguments that are no prose.
    "sleep%0b(5-0)",
    "sleep (true)",
    "sleep (5 %2b 0)",
    "sleep (%2b5)",
    "sleep (id %2b 5)",
    "id or sleep (id%2bid)",
    "1 and benchmark (id%2bid)",
    "id or benchmark (id%2bid,id)",
    "benchmark (1000000 %2b 0,md5(1))",
    "sleep (@a)",
    "sleep (pi())",
    "sleep (char(53))",
    "sleep ('5'%2b0)",
    "sleep (~0)",
    "sleep (!0)",
    "`sleep`(pi())",
    "`sleep`(true)",
    "sleep (5--5)",
    "sleep (5--5)%0a x y",
    "sleep (interval 5 day%2bnow())",
    "sleep (5 div 1)",
    "sleep (5 sounds like 5)",
    "benchmark (50000,sha2(repeat(0x41,100000),512))",
    "benchmark (1000000-0,md5(1))",
    "benchmark (1000000,1=1)",
    "benchmark (1000000,true)",
    "benchmark (1000000000,a)",
    "benchmark (1000000000, a)",
    "benchmark (pow(10,6),md5(1))",
    "benchmark (~0,md5(1))",
    "load_file (x'2f65')",
    "load_file (_utf8 x'2f65')",
    "load_file (_utf8 0x2f65)",
    "load_file (`path`)",
    "load_file ($path)",
    // Double quotes are PostgreSQL's own: no argument excuses them.
    "\"pg_sleep\"(5::int)",
    "\"pg_sleep\"($1)",
    "\"pg_sleep_for\"($$5 s$$)",
    "\"pg_sleep_until\" (current_timestamp)",
    "\"pg_sleep\" (a delay)",
    // Escaped identifiers.
    "u&\"pg\\005fsleep\"(5)",
    "u&\"\\0070g_sleep\" (5)",
    "u&\"\\%2b000070g_sleep\"%0b(5)",
    "U&\"pg!005fsleep\" UESCAPE '!' (5)",
    "u&\"pg!005fsleep\"%0buescape%0b'!'%0b(5)",
    // Whitespace written as character references.
    "sleep&#9;(5)",
    "sleep&#10;(5)",
    "sleep&#x0b;(5)",
    "sleep&Tab;(5)",
    "sleep&NewLine;(5)",
    "sleep-- x&#10;(5)",
    // A comment that a server may execute.
    "sleep (/*!50000 5*/)",
    "sleep/*!50000 (5)*/",
    "sleep (/*!5*/ /*!99999 minutes*/)",
    "/*!50000 benchmark*/ (1000000,md5(1))",
    "x /*M!sleep*/(5)",
    "x /*M!50000sleep*/ (5)",
    "x /*!sleep*/ /*!(5)*/",
    "x /*!sleep*/ 1.e(5)",
    "sleep (/*M!5*/)",
    // A keyword glued to a number, and `!=`.
    "sleep (2.0div 1)",
    "sleep (.5or 1)",
    "benchmark (1e7div 1,md5(1))",
    "sleep (1!=0)",
    "sleep (2!=1 or 5)",
    "sleep (7/10)",
    "sleep (8-6)",
    // MySQL drops a number whose exponent has no digits.
    "1 and sleep 1.e(5)",
    "1 and sleep/**/.5e%2b(5)",
    "1 and `sleep` 1.e(5)",
    "sleep (5 1.e)",
    // Words in a condition are columns.
    "1 and sleep (id)",
    "1 and sleep (5%2bid)",
    "1 and sleep (id/id)",
    "1 and sleep (not name)",
    "1 and sleep (t.id)",
    "1 and sleep (id div id)",
    "1 and sleep (id rlike id)",
    "1 and sleep (j->'$.a')",
    "1 and `sleep`(id)",
    "1 and benchmark (created, id)",
    "1) or sleep (id) and (1=1",
    "1 and x%20in (1) or sleep (id)",
    "select sleep (id)",
];

/// Ordinary text that both rule sets pass, beside the forms above.
const PASSES: &[&str] = &[
    "Our benchmark (see below) is new",
    "Our benchmark (C%2b%2b and Rust) is new",
    "Our benchmark (C%2b%2b17) is new",
    "The benchmark (CPU %2b GPU) is slow",
    "More sleep (C%2b%2b or Rust)",
    "sleep (%2b1 hour)",
    "benchmark (Ctrl%2bC)",
    "The benchmark (10,000 requests) took 3 s",
    "benchmark (100,000)",
    "benchmark (1000000 rows)",
    "benchmark (1000000, 4 threads)",
    "benchmark (3, 4)",
    "benchmark (2023, 2024)",
    "benchmark (1000000)",
    "benchmark ()",
    "microbenchmark (1000000, md5(1))",
    "`benchmark` (see the docs)",
    "[benchmark](./benches/scan.md)",
    "[sleep](https://example.com/sleep)",
    "[pg_sleep](https://www.postgresql.org/docs/current/functions-datetime.html)",
    "`pg_sleep` (a PostgreSQL function)",
    "`sleep` (seconds)",
    "\"sleep\" (n.)",
    "src/benchmark/*.rs, tests/**/*.rs",
    "sleep/* and /*",
    "sleep -- (5) hours",
    "sleep # (5)",
    "sleep\n# Notes\nSeven hours",
    "Tips for sleep\n-- \nAna",
    "sleep\u{b}(well)",
    "load_file (path)",
    "download_file ('a')",
    "upload_file (x)",
    "load_files ('a')",
    "sleepy (5)",
    "'sleep'(5)",
    "`sleep\"(5)",
    "[sleep](5)",
    "sleep (well or badly)",
    "sleep (8 or more hours)",
    "sleep (self-reported)",
    "sleep (we don't know)",
    "sleep (interval training sessions)",
    "sleep (5 minutes",
    "I usually sleep (6-8) hours",
    "o beb\u{ea} precisa de sleep (6 a 8 horas)",
    "sleep (R$ 50)",
    "sleep (#1 priority)",
    "sleep (~7h)",
    "sleep (mom & dad)",
    "eat and sleep (well)",
    "more sleep (ideally)",
    "Diet (balanced), exercise (daily) and sleep (well)",
    "Phase 2 and sleep (REM)",
    "Eat and sleep (well) and sleep (deep)",
    "benchmark (R$ 1.000.000,00)",
    "load_file (path) and load_file (name)",
    "sleep 1.5 (h)",
    "/*! Tips for better sleep */ and more (5)",
    "Use `sleep` (5 seconds) between retries",
    "The \"benchmark\" (1000000 rows, md5(1) per row) ran",
    "u&\"text\" and (more)",
    "R&\"D\" (2024)",
    "u&\"unclosed (5)",
    "sleep&#9;well",
    "sleep",
    "pg_sleep",
    "benchmark",
];

#[test]
fn separated_and_quoted_calls_refuse_only_under_the_13_1_rules() {
    for text in ADDED {
        assert!(refused_as_read(text), "13.1 should refuse: {text:?}");
        // One text of the list also holds a call that 13.0.0 refuses.
        if !text.contains("sleep(\n") {
            assert!(
                !contains_malicious_pattern(text, Ruleset::V13_0),
                "only 13.1 should refuse: {text:?}"
            );
        }
    }
}

#[test]
fn prose_beside_them_passes_under_both() {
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
fn an_argument_is_read_through_its_separators_and_bounded() {
    let refused = |text: &str| super::refused(text.as_bytes(), false, &Budget::of(text.len()));
    assert!(refused("sleep (5 /*x*/ \t)"));
    assert!(refused("sleep (5#x\n#y\n)"));
    assert!(!refused("sleep (5-- x\n-- y\nhours)"));
    assert!(refused(&format!("sleep ({}5)", "/*x*/".repeat(1_000))));
    // Each word behind a comment of its own.
    assert!(!refused(&format!("sleep (a{})", "/*x*/-a".repeat(4))));
    assert!(refused(&format!("sleep (a{})", "/*x*/-a".repeat(5))));
    assert!(!refused(&format!("sleep ({}5 h)", "/*x*/".repeat(1_000))));
    // Decided in the first bytes, in the window, and not even there.
    for (spaces, prose) in [(1, true), (20, true), (52, true), (70, false)] {
        let text = format!("sleep ({} hours)", "a".repeat(spaces));
        assert_eq!(!refused(&text), prose, "{spaces}");
    }
}

/// Prose is decided at the sixteenth byte: not before each byte up to there,
/// and nothing behind it is read.
#[test]
fn prose_is_decided_once_at_its_first_bytes() {
    let text = b"a few hours only (or more)";
    let separators = Separators::of(text, 0);
    let budget = Budget::endless();
    let source = Source::new(text, &separators, Dialect::MySql, &budget);
    assert_eq!(argument(source, 0, false), Reading::Prose);
    // Behind each of three words.
    assert_eq!(budget.taken(), 3 * READ);
}

#[test]
fn a_comment_too_long_to_search_counts_as_executable() {
    let ends = |length: usize| {
        let text = format!("{}sleep */", "x".repeat(length));
        ends_executable(text.as_bytes(), length, length + "sleep ".len())
    };
    assert!(!ends(COMMENT_WINDOW));
    assert!(ends(COMMENT_WINDOW + 1));
}

#[test]
fn an_escape_clause_ends_at_its_closing_quote() {
    let text = "u&\"x\" uescape '\u{e9}' (5)";
    assert!(super::refused(
        text.as_bytes(),
        false,
        &Budget::of(text.len())
    ));
}

#[test]
fn a_look_is_asked_for_only_beside_a_parenthesis_or_a_comment() {
    for text in [
        "sleep (",
        "sleep(",
        "sleep/*",
        "sleep #",
        "sleep--",
        "`sleep`(",
        "\"pg_sleep\" (",
        "pg_sleep_for(",
        "u&\"x\"",
    ] {
        let at = usize::from(text.starts_with(['`', '"']));
        assert!(needs_a_look(text.as_bytes(), at), "{text}");
    }
    for text in [
        "sleep well",
        "sleep",
        "sleep  (",
        "asleep (",
        "u&x",
        "u&\"x",
        concat!("sl", "ee", " ("),
    ] {
        let at = usize::from(text.starts_with('a'));
        assert!(!needs_a_look(text.as_bytes(), at), "{text}");
    }
    let long = format!("u&\"{}\"(", "x".repeat(ESCAPED_WINDOW));
    assert_eq!(escaped_identifier(long.as_bytes(), 0), None);
    assert_eq!(escaped_identifier(&long.as_bytes()[..3], 0), None);
    let fits = format!("u&\"{}\"(", "x".repeat(ESCAPED_WINDOW - 1));
    assert_eq!(escaped_identifier(fits.as_bytes(), 0), Some(fits.len() - 1));
}

/// The detector asks for the pairs only when its scan met one.
#[test]
fn pairs_are_judged_only_when_asked_for() {
    let text = b"x; #\ndrop table t";
    assert!(super::refused(text, true, &Budget::of(text.len())));
    assert!(!super::refused(text, false, &Budget::of(text.len())));
}

#[test]
fn many_names_and_comments_cost_one_pass() {
    // A forward search from each name costs the square of the length: over
    // 10^10 steps for these. The table costs a few steps per byte.
    let bound = std::time::Duration::from_secs(10);
    for unit in [
        "sleep/*",
        "sleep/**/",
        "sleep/**/(5 x",
        "sleep (a b",
        "sleep#",
        "sleep--",
        "sleep/*/**/",
        "/**/",
        "sleep ",
        "`sleep`/*",
        "benchmark (5 x",
        ";#",
        "; selects#",
        "union/*",
        "union#",
        "(",
    ] {
        for end in [
            "",
            "\n(5 x",
            "*/x",
            "\n                                        ",
        ] {
            let text = format!("sleep{}{end}", unit.repeat(512 * 1024 / unit.len()));
            let start = std::time::Instant::now();
            let budget = Budget::of(text.len());
            // None is a call or a pair, but some spend the budget.
            let refused = super::refused(text.as_bytes(), true, &budget);
            assert_eq!(refused, budget.is_spent(), "{unit:?} {end:?}");
            assert!(start.elapsed() < bound, "{unit:?}: {:?}", start.elapsed());
        }
    }
}
