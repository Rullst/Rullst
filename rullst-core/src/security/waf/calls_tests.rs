//! Calls whose name and parenthesis a separator or quotes keep apart, the
//! prose beside them, and the table of separators against a plain reader.

#![allow(clippy::unwrap_used)]

use super::super::Ruleset;
use super::super::text::contains_malicious_pattern;
use super::*;

/// Refused under `behavior = "13.1"`, accepted by 13.0.0.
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
    "[sleep](5)",
    "`benchmark`(1000000,md5(1))",
    "`load_file`('/etc/hosts')",
    "load_file ('/etc/hosts')",
    "load_file/**/(0x2f6574632f686f737473)",
    "load_file (char(47))",
    "load_file#%0a((select 1))",
];

/// Ordinary text that both rule sets pass, beside the forms above.
const PASSES: &[&str] = &[
    "Our benchmark (see below) is new",
    "The benchmark (10,000 requests) took 3 s",
    "benchmark (100,000)",
    "benchmark (1000000 rows)",
    "benchmark (1000000, sorted)",
    "benchmark (1000000, 4 threads)",
    "benchmark (3, 4)",
    "benchmark (2023, 2024)",
    "benchmark (2024, rust (stable))",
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
    "sleep",
    "pg_sleep",
    "benchmark",
];

#[test]
fn separated_and_quoted_calls_refuse_only_under_the_13_1_rules() {
    for text in ADDED {
        assert!(
            contains_malicious_pattern(text, Ruleset::V13_1),
            "13.1 should refuse: {text:?}"
        );
        // One text of the list also holds a call that 13.0.0 refuses.
        if !text.contains("sleep(\n") {
            assert!(
                !contains_malicious_pattern(text, Ruleset::V13_0),
                "13.0.0 accepted: {text:?}"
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
fn the_shapes_of_arguments() {
    let benchmark = |text: &str| benchmark_arguments(text.as_bytes());
    assert!(benchmark("100000,x("));
    assert!(!benchmark("99999,x("));
    assert!(benchmark("1e5,x("));
    assert!(benchmark("5+5,x("));
    assert!(benchmark("5 + 5 , x ("));
    assert!(benchmark("5+("));
    assert!(!benchmark("5-5,x("));
    assert!(!benchmark("5+x,x("));
    assert!(!benchmark("100000;x("));
    assert!(!benchmark("100000,x"));
    assert!(!benchmark("100000,("[..7].trim_end()));
    assert!(benchmark("100000,("));
    for end in [")", " )", "+", "-", "*", "/", "%"] {
        assert!(benchmark(&format!("100000,1{end}")), "{end}");
    }
    assert!(!benchmark("100000,1"));
    assert!(!benchmark("100000,1 x"));
    for start in ["'", "\"", "@", "`"] {
        assert!(benchmark(&format!("100000,{start}")), "{start}");
    }

    let file = |text: &str| file_argument(text.as_bytes());
    assert!(file("'a") && file("\"a") && file("(a") && file("@a") && file("0x2f") && file("c_1 ("));
    assert!(!file("a") && !file("0") && !file("") && !file(".(") && !file("a.b("));
}

#[test]
fn an_argument_is_read_through_its_separators_and_bounded() {
    let read = |text: &str| {
        let separators = Separators::of(text.as_bytes(), Dialect::MySql);
        String::from_utf8(argument(text.as_bytes(), &separators, 0)).unwrap()
    };
    assert_eq!(read("  5 /*x*/ \t)"), "5 )");
    assert_eq!(read("5#x\n#y\n)"), "5 )");
    assert_eq!(read(""), "");
    assert_eq!(read(&"5".repeat(200)).len(), ARGUMENT_WINDOW);
    let far = format!("{}5)", "/*x*/".repeat(1_000));
    assert_eq!(read(&far), "5)");
}

/// Where the separators at `at` end, read forward as the documentation of
/// each dialect describes them.
fn plain_end(text: &[u8], mut at: usize, dialect: Dialect) -> usize {
    'separator: loop {
        let rest = &text[at..];
        match rest {
            [b' ' | b'\t' | b'\n' | b'\r' | b'\x0b' | b'\x0c', ..] => at += 1,
            [b'/', b'*', ..] => {
                let (mut depth, mut inner) = (1_usize, at + 2);
                while depth > 0 {
                    match &text[inner.min(text.len())..] {
                        [] => return at,
                        [b'*', b'/', ..] => (depth, inner) = (depth - 1, inner + 2),
                        [b'/', b'*', ..] if dialect == Dialect::PostgreSql => {
                            (depth, inner) = (depth + 1, inner + 2);
                        }
                        _ => inner += 1,
                    }
                }
                at = inner;
            }
            [b'-', b'-', ..] | [b'#', ..] => {
                if rest[0] == b'#' && dialect == Dialect::PostgreSql {
                    return at;
                }
                for (offset, byte) in rest.iter().enumerate() {
                    if *byte == b'\n' || (*byte == b'\r' && dialect == Dialect::PostgreSql) {
                        at += offset;
                        continue 'separator;
                    }
                }
                return at;
            }
            _ => return at,
        }
    }
}

#[test]
fn the_table_agrees_with_a_plain_reader_on_every_short_text() {
    let alphabet = b"/*-#\n\r x";
    let mut texts = vec![Vec::new()];
    for length in 1..=6 {
        let longer: Vec<Vec<u8>> = texts
            .iter()
            .filter(|text| text.len() == length - 1)
            .flat_map(|text| {
                alphabet
                    .iter()
                    .map(|byte| [text.as_slice(), &[*byte]].concat())
            })
            .collect();
        texts.extend(longer);
    }
    for text in &texts {
        for dialect in [Dialect::MySql, Dialect::PostgreSql] {
            let separators = Separators::of(text, dialect);
            for at in 0..=text.len() {
                assert_eq!(
                    separators.end(at),
                    plain_end(text, at, dialect),
                    "{dialect:?} {:?} at {at}",
                    String::from_utf8_lossy(text)
                );
            }
        }
    }
    assert!(texts.len() > 200_000);
}

#[test]
fn many_names_and_comments_cost_one_pass() {
    // A forward search from each name costs the square of the length: over
    // 10^10 steps for these. The table costs a few steps per byte.
    let bound = std::time::Duration::from_secs(10);
    for unit in [
        "sleep/*",
        "sleep/**/",
        "sleep#",
        "sleep--",
        "sleep/*/**/",
        "/**/",
        "sleep ",
        "`sleep`/*",
        "benchmark (",
    ] {
        let text = format!("sleep{}", unit.repeat(512 * 1024 / unit.len()));
        let start = std::time::Instant::now();
        assert!(!split_call(text.as_bytes()), "{unit:?}");
        assert!(start.elapsed() < bound, "{unit:?}: {:?}", start.elapsed());
    }
}
