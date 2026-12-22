//! Arguments that are prose, and those that are not.

use super::*;

fn prose(argument: &str, benchmark: bool) -> bool {
    is_prose(argument.as_bytes(), false, benchmark).is_some_and(|prose| prose)
}

#[test]
fn values_side_by_side_words_and_broken_expressions_are_prose() {
    for argument in [
        "",
        " )",
        "seconds)",
        "see below)",
        "7 to 9 hours)",
        "7-9 hours)",
        "8+ hours)",
        "8+)",
        "5%)",
        "~3 s)",
        "<5 ms)",
        "1/2 an hour)",
        "n.)",
        "e.g. a nap)",
        "src/main.rs)",
        "gpt-4)",
        "well-rested)",
        "don't)",
        "caf\u{e9})",
        "5s)",
        "5d)",
        "https://example.com)",
        "why?)",
        "[#4072])",
        "[`f46b2e1`](https://example.com))",
        "5; then",
        "/etc)",
        ".)",
        "select one)",
        "case study)",
        "not a nap)",
        "true story)",
        "5, 10)",
        ",)",
        "interval training)",
        "interval 5 day off)",
    ] {
        assert!(prose(argument, false), "{argument:?}");
    }
}

#[test]
fn values_expressions_and_literals_are_not() {
    for argument in [
        "5)",
        "5",
        "0.5)",
        ".5)",
        "5.)",
        "1e6)",
        "0xff)",
        "0b11)",
        "-5)",
        "+5)",
        "5+0)",
        "5 + 0)",
        "5+ 3)",
        "5+ true)",
        "5+ pi())",
        "5-x)",
        "x-5*2)",
        "x=1)",
        "5 div 2)",
        "5 or 0)",
        "not 0)",
        "true)",
        "is true)",
        "null)",
        "current_user)",
        "(5))",
        "pi())",
        "pi ())",
        "'5')",
        "\"5\")",
        "x'35')",
        "n'5')",
        "_utf8 x'35')",
        "_utf8 0x35)",
        "_utf8'don't')",
        "@a)",
        "$a)",
        "`a`)",
        "{fn pi()})",
        "\\n)",
        "interval 5 day)",
        "interval 5 day+x)",
        "a+interval 5 day)",
        "case x when 1 then 5 end)",
        "case x when 1 then 5 end*2)",
        "5 sounds like 5)",
        "5 member of ('[5]'))",
    ] {
        assert!(!prose(argument, false), "{argument:?}");
    }
}

#[test]
fn a_benchmark_is_idle_with_small_numbers_only() {
    for argument in [
        ")",
        "1000000)",
        "100,000)",
        "1,000,000)",
        "3, 4)",
        "3.5, 4)",
        "99999, 1)",
        "2023, sorted)",
        "fast, slow)",
        "1000000 rows)",
        "1000000, 4 threads)",
        "3, see below)",
        "5+5)",
        "5,)",
    ] {
        assert!(prose(argument, true), "{argument:?}");
    }
    for argument in [
        "100000, 1)",
        "1e5, 1)",
        "1000000, sorted)",
        "3, true)",
        "3, md5(1))",
        "3, 1+1)",
        "5*5, 1)",
        "x, true)",
        "-1, 1)",
        "'5', 1)",
        "3, 'x')",
    ] {
        assert!(!prose(argument, true), "{argument:?}");
    }
}

#[test]
fn a_cut_argument_is_decided_only_by_what_it_holds() {
    let cut = |argument: &str| is_prose(argument.as_bytes(), true, false);
    assert_eq!(cut("see below and"), Some(true));
    assert_eq!(cut("see below"), None);
    assert_eq!(cut("5"), None);
    assert_eq!(cut("5 "), None);
    assert_eq!(cut("pi()"), Some(false));
    assert_eq!(cut(""), None);
}

#[test]
fn each_listed_word_joins_values_or_is_one() {
    for keyword in KEYWORDS {
        let keyword = String::from_utf8_lossy(keyword);
        assert!(!prose(&format!("5 {keyword} 5)"), false), "{keyword}");
        assert!(prose(&format!("5 {keyword}s 5)"), false), "{keyword}");
    }
    for value in VALUES {
        let value = String::from_utf8_lossy(value);
        assert!(!prose(&format!("{value})"), false), "{value}");
        assert!(prose(&format!("{value}s)"), false), "{value}");
    }
}
