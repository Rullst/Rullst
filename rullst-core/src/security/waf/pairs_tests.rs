//! Word pairs with a comment between the words.

#![allow(clippy::unwrap_used)]

use super::super::Ruleset;
use super::super::budget::{Budget, START, refused_as_read};
use super::super::separators::{Dialect, Separators};
use super::super::text::contains_malicious_pattern;
use super::*;

/// `union` glued to a value: refused as [`ADDED`], by the detector's own scan,
/// because no comment stands in the pair.
const GLUED: &[&str] = &[
    "1.0union select 1",
    "1e1union select 1",
    ".1union select 1",
    "1 -1e1union select 1",
    "1e%2b1union all select 1",
    "\\Nunion select 1",
];

/// What the 13.1 rules add.
const ADDED: &[&str] = &[
    "1 union#x\nselect 1",
    "1 union-- x\nselect 1",
    "1 union--\nselect 1",
    "1 union/*/**/*/select 1",
    "1 union all#\nselect 1",
    "1 union#\nall select 1",
    "1 union distinct--\nselect 1",
    "1 union#\n(select 1)",
    "1 union(/*/**/*/(select 1))",
    "1'union#\nselect 1,2--",
    "waitfor--\ndelay '0:0:5'",
    "waitfor/*/**/*/delay '0:0:5'",
    "waitfor#\ntime '10:00'",
    "into#\noutfile '/tmp/x'",
    "into/*/**/*/dumpfile '/tmp/x'",
    "1;drop--\ntable users",
    "1;drop/*/**/*/table users",
    "1;--\ndrop table users",
    "1; #\n drop #\n database x",
    "1;create--\nuser x",
    "1;alter#\ntable x",
    "1;truncate--\ntable x",
    "1;delete--\nfrom x",
    "1;insert#\ninto x",
    "1;declare--\n@a int",
    "1;select--\n* from x",
    "1;select#\n1",
    "1;update--\nx set a=1",
    "1;update x--\nset a=1",
    "1;--\nupdate x set a=1",
    // Too short for the `statements` module.
    "1;update--\nx set",
    "1;update a.docs--\nset it",
    "1 union#&#10;select x",
    "1 union%23%0aselect 1",
    // A server executes such a comment or skips it, by its version.
    "1 /*M!union*/select 1",
    "1 /*M!100000 union*/ select 1",
    "1 union /*M!100000 select*/ 1",
    "1 /*!50000union*/ /*!99999x*/ select 1",
    "1 union /*!99999x*/ /*!50000select*/ 1",
    "1 /*!50000union*//*!99999x*//*!50000select*/ 1",
    "1 /*!50000union*/--\nselect 1",
    "1 /*!50000union*/#\n/*!50000select*/ 1",
    "1 union#\n/*!50000select*/ 1",
    "1 /*!50000union#\n*/ select 1",
    "1 /*!50000union/*x*/select*/ 1",
    "1 union /*!50000all*/ /*!99999x*/(/*!50000select*/ 1)",
    "1 /*!50000into*/#\noutfile '/tmp/x'",
    "1;/*!50000drop*/#\ntable users",
    "1;/*!50000update*/ x/**/set a=1",
    // A server ends a number before the word behind it.
    "1.0union#\nselect 1",
    "1.0union/*!99999x*//*!50000select*/ 1",
    "1.0into#\noutfile '/tmp/x'",
    "1;truncate/**/users",
    "1;/*/**/*/truncate users",
    "1;truncate--\nusers",
    "1;truncate/*!99999x*/ /*!50000users*/",
    // SQL Server.
    "1;--\nexec sp_x",
    "1;--\nexec('x')",
    "1;/*/**/*/exec sp_x",
    "1;-- #\nexec sp_x",
    "1;--\nshutdown",
    "1;#\nshutdown",
    "1;--\nshutdown with nowait",
    "1;/*/**/*/shutdown--",
    // MySQL drops a number whose exponent has no digits.
    "1 union 1.e(select 1)",
    "1 union all 1.e(select 1)",
    "1 union (1.e(select 1))",
    "1 union .5e%2b(select 1)",
];

/// Ordinary text beside them, which both rule sets pass.
const PASSES: &[&str] = &[
    "the union # of sets\nis selected",
    "reunion#\nselect one",
    "union # members select a chair",
    "waitfor # a\ndelayed",
    "into # the\noutfiles",
    "drop # it\ntable of contents",
    "color: #fff;\n# drop\ntables",
    "a; # note\ndropping table",
    "a; -- see\nselect one option",
    "a; update -- the\ndocs, set it",
    "a; update #\n",
    "a;\n # run it\nexec true",
    "a; # run it\nexec \"$@\"",
    "a; # half close\nshutdown S, 1",
    "a; # both ways\nshutdown(sock, SHUT_WR)",
    "a; -- see\nexecutive summary",
    "union 1.5e(x)",
    "the 1stunion select committee",
    "covid19union select",
    "users#\nselect a row",
    "info#\noutfile names",
    "a1.0union select",
    "a; # note\ntruncate long names",
    "a; -- keep it short\ntruncate the list",
    "a union of 1.5 members selects",
    "/*! theme v1 */ .union { color: red } /*! select */",
];

#[test]
fn split_pairs_refuse_only_under_the_13_1_rules() {
    for text in ADDED.iter().chain(GLUED) {
        assert!(refused_as_read(text), "13.1 should refuse: {text:?}");
        assert!(
            !contains_malicious_pattern(text, Ruleset::V13_0),
            "only 13.1 should refuse: {text:?}"
        );
    }
    for text in PASSES {
        for rules in [Ruleset::V13_0, Ruleset::V13_1] {
            assert!(
                !contains_malicious_pattern(text, rules),
                "{rules:?} should pass: {text:?}"
            );
        }
    }
}

fn pair(text: &str) -> bool {
    let separators = Separators::of(text.as_bytes(), 0);
    let budget = Budget::of(text.len());
    let source = Source::new(text.as_bytes(), &separators, Dialect::MySql, &budget);
    pair_at(source, 0)
}

#[test]
fn a_gap_is_read_with_each_comment_executed_and_skipped() {
    let places = |text: &str| {
        let separators = Separators::of(text.as_bytes(), 0);
        let budget = Budget::of(text.len());
        let source = Source::new(text.as_bytes(), &separators, Dialect::MySql, &budget);
        let gap = Gap::at(source, 0);
        let mut places = gap.places[..gap.length].to_vec();
        places.sort_unstable();
        places.dedup();
        (places, gap.comment, gap.beyond)
    };
    assert_eq!(places("  x"), (vec![2], false, false));
    assert_eq!(places(" /**/x"), (vec![5], true, false));
    assert_eq!(places("*/ x"), (vec![3], true, false));
    assert_eq!(places("/*!50000 x*/ y"), (vec![9, 13], true, false));
    assert_eq!(places("/*m!x*/y"), (vec![4, 7], true, false));
    assert_eq!(places("/*!50000 /*a*/ x*/ y").0, vec![15, 19]);
    // More than is read.
    assert!(places(&"/*!x*/".repeat(PLACES * 2)).2);
    assert!(!places(&format!("/*!{}*/", "x".repeat(1_000))).2);
}

#[test]
fn only_a_word_start_starts_a_pair() {
    for (text, at, starts) in [
        ("union", 0, true),
        ("a union", 2, true),
        ("reunion", 2, false),
        ("1union", 1, true),
        ("/*!50000union", 8, true),
        ("/*!union", 3, true),
        ("/*m!100000union", 10, true),
        ("50000union", 5, true),
        ("1.5union", 3, true),
        ("a1.5union", 4, false),
        ("1stunion", 3, false),
        ("nunion", 1, false),
        ("\\nunion", 2, true),
    ] {
        assert_eq!(starts_word(text.as_bytes(), at), starts, "{text}");
    }
}

#[test]
fn a_pair_needs_a_comment_and_is_bounded() {
    assert!(!pair("union select"));
    assert!(!pair("into outfile"));
    assert!(pair("union#\nselect"));
    assert!(!pair("union all#\nall select"));
    let nested = |depth: usize| format!("union#\n{}select", "(".repeat(depth));
    assert!(pair(&nested(5)));
    assert!(pair(&nested(UNION_STEPS * 2)));
    assert!(!pair(&format!("union {}x", "(".repeat(UNION_STEPS * 2))));
    let update = |length: usize| format!("; update#\n{} set", "a".repeat(length));
    assert!(pair(&update(NAME_WINDOW)));
    assert!(!pair(&update(NAME_WINDOW + 1)));
}

/// The `statements` module reads most of these as well, at a higher cost.
#[test]
fn a_verb_and_its_second_word_are_enough_for_a_statement() {
    let found = |text: &str| {
        let separators = Separators::of(text.as_bytes(), 0);
        let budget = Budget::of(text.len());
        let source = Source::new(text.as_bytes(), &separators, Dialect::MySql, &budget);
        statement(source, 1, &Gap::at(source, 1))
    };
    for (verb, second) in [
        ("drop", "table"),
        ("create", "user"),
        ("alter", "database"),
        ("truncate", "table"),
        ("delete", "from"),
        ("insert", "into"),
        ("declare", "@a"),
        ("select", "*"),
        ("select", "1"),
        ("update", "x set"),
        ("update", "a.x set"),
    ] {
        assert!(found(&format!(";{verb}#\n{second}")), "{verb} {second}");
        assert!(found(&format!(";#\n{verb} {second}")), "{verb} {second}");
        assert!(!found(&format!(";{verb} {second}")), "{verb} {second}");
        assert!(
            !found(&format!(";{verb}#\nthe {second}")),
            "{verb} {second}"
        );
    }
}

/// The cheap test in the scan misses no pair.
#[test]
fn whatever_is_a_pair_may_be_split() {
    for text in ADDED {
        let text = text
            .to_lowercase()
            .replace("&#10;", "\n")
            .replace("%23%0a", "#\n")
            .replace("%2b", "+");
        let bytes = text.as_bytes();
        let separators = Separators::of(bytes, 0);
        let pairs = |at: usize| {
            [Dialect::MySql, Dialect::PostgreSql]
                .into_iter()
                .any(|dialect| {
                    let budget = Budget::of(bytes.len());
                    pair_at(Source::new(bytes, &separators, dialect, &budget), at)
                })
        };
        let at = (0..bytes.len()).find(|at| pairs(*at)).unwrap();
        assert!(may_be_split(bytes, at), "{text:?}");
    }
    for text in [
        "union select",
        "; x",
        "into the",
        "a#",
        "; drop table",
        "union (x",
    ] {
        assert!(!may_be_split(text.as_bytes(), 0), "{text:?}");
    }
}

/// A crafted body may hold a `;` at every other byte.
#[test]
fn a_semicolon_is_read_further_only_before_a_verb_or_a_separator() {
    for text in ["; ", ";#", ";/", ";dr"] {
        assert!(first_word(text.as_bytes(), 0), "{text:?}");
    }
    for text in [";", ";;", ";zz", ";d;", ";1"] {
        assert!(!first_word(text.as_bytes(), 0), "{text:?}");
    }
}

/// The ends of comments that were read as executed lead on one by one.
#[test]
fn a_gap_is_read_in_a_bounded_number_of_steps() {
    let beyond = |ends: usize| {
        let text = format!("union/*!a*/{} x", "*/".repeat(ends));
        let separators = Separators::of(text.as_bytes(), 0);
        let budget = Budget::of(text.len());
        let source = Source::new(text.as_bytes(), &separators, Dialect::MySql, &budget);
        Gap::at(source, "union".len()).beyond
    };
    assert!(!beyond(2 * PLACES - 3));
    assert!(beyond(2 * PLACES - 2));
}

/// MySQL and MariaDB each execute the comments of their versions, so what one
/// of them reads is a statement when it is none with all comments skipped.
#[test]
fn a_statement_is_read_as_each_server_executes_its_comments() {
    let long = "x".repeat(10_000);
    for text in [
        "1; insert /*!80000 users*/ values (1)",
        "1; insert /*!80000 users*/values (1)",
        "1; insert /*!80000 users */ /*!80000 values*/ (1)",
        "1; insert /*!98999 users*/ values (1)",
        "1; insert /*!100100 users*/ values (1)",
        "1; insert /*m!100100 users*/ values (1)",
        "1; insert /*m! users*/ values (1)",
        "1; insert /*m!98999 users*/ values (1)",
        // One comment is executed by a server that skips the other.
        "1; insert /*!80000 users*/ /*m! x y*/ values (1)",
        "1; insert /*!100100 users*/ /*!80000 x y*/ values (1)",
        // MySQL skips the second one from 8.1 on.
        "1; insert /*!80000 users*/ /*!100100 x y*/ values (1)",
        "1; insert /*!100100 users*/ /*!50699 values*/ (1)",
        "1; insert /*m! users*/ /*!80000 x y*/ values (1)",
        // MariaDB has no version that is not executed in its own comments.
        "1; insert /*m!99000 users*/ values (1)",
        "1; insert /*m!99000 users*/ /*!100100 values*/ (1)",
        // The skipped comment ends behind the one in it.
        "1; insert /*!80000 users*//*!99999 /* */ x*/ values (1)",
        &format!("1; insert /*!80000 users*/ /*!99999 /*{long}*/ {long}*/ values (1)"),
    ] {
        assert!(refused_as_read(text), "13.1 should refuse: {text:?}");
        assert!(
            !contains_malicious_pattern(text, Ruleset::V13_0),
            "{text:?}"
        );
    }
    // No server reads a statement in these.
    for text in [
        "1; insert /*!99999 users*/ values (1)",
        "1; insert /*!99000 users*/ values (1)",
        "1; insert /*!100100 users*/ /*!50700 values*/ (1)",
        "1; insert /*!80000 users*//*!99999 /* */ values (1)",
        &format!("1; insert users /*!99999 {long}*/ below"),
        "1; insert /*!80000 x y*/ (1)",
        // No version of a server skips the second one and reads the first.
        "1; insert /*!80100 users*/ /*!80000 x y*/ values (1)",
    ] {
        assert!(
            !contains_malicious_pattern(text, Ruleset::V13_1),
            "{text:?}"
        );
    }
}

/// What the detector reads itself is not read again.
#[test]
fn a_statement_without_a_comment_is_only_passed() {
    let taken = |text: &str| {
        let separators = Separators::of(text.as_bytes(), 0);
        let budget = Budget::endless();
        let source = Source::new(text.as_bytes(), &separators, Dialect::MySql, &budget);
        assert!(!pair_at(source, 0), "{text}");
        budget.taken()
    };
    assert_eq!(taken("; insert x; #\n"), " insert x".len() + START);
    assert_eq!(taken("; insert x"), " insert x".len() + START);
    assert!(taken("; insert #\nx") > 100);
}
