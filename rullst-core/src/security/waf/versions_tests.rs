//! Which comments each server reads as SQL, as MySQL 8.0 and 8.4 and MariaDB
//! 11.3 do.

#![allow(clippy::unwrap_used)]

use super::super::budget::{Budget, START, refused_as_read};
use super::super::separators::Separators;
use super::*;

const SERVERS: [Server; 3] = [Server::MySql, Server::MySql81, Server::MariaDb];

/// The version of a comment and its content, for one server.
fn read(text: &str, server: Server) -> Option<(u32, &str)> {
    let comment = Versioned::at(text.as_bytes(), 0, server)?;
    Some((comment.version, &text[comment.content..]))
}

#[test]
fn a_version_has_five_digits_or_six() {
    // MySQL, MySQL from 8.1 on and MariaDB.
    for (text, versions) in [
        ("/*!x", [(0, "x"); 3]),
        ("/*!5000x", [(0, "5000x"); 3]),
        ("/*!50001x", [(50_001, "x"); 3]),
        ("/*!50001 2", [(50_001, " 2"); 3]),
        ("/*!050001x", [(5_000, "1x"), (5_000, "1x"), (50_001, "x")]),
        (
            "/*!050001 x",
            [(5_000, "1 x"), (50_001, " x"), (50_001, " x")],
        ),
        (
            "/*!050001\n",
            [(5_000, "1\n"), (50_001, "\n"), (50_001, "\n")],
        ),
        ("/*!050001", [(5_000, "1"), (5_000, "1"), (50_001, "")]),
        (
            "/*!1002003 ",
            [(10_020, "03 "), (10_020, "03 "), (100_200, "3 ")],
        ),
        (
            "/*m!100200 x",
            [(10_020, "0 x"), (100_200, " x"), (100_200, " x")],
        ),
    ] {
        for (server, version) in SERVERS.into_iter().zip(versions) {
            assert_eq!(read(text, server), Some(version), "{text}");
        }
    }
    for text in ["/*x", "/* !x", "/*mx", "!", ""] {
        assert_eq!(read(text, Server::MySql), None, "{text}");
    }
}

#[test]
fn some_versions_are_for_one_server_only() {
    // As in [`SERVERS`]; then which of the last two are
    // read as well.
    for (text, executes, read) in [
        ("/*!x", [true, true, true], [false, false]),
        ("/*!50699x", [true, true, true], [false, false]),
        ("/*!50700x", [true, true, false], [false, true]),
        ("/*!98999x", [true, true, false], [false, true]),
        ("/*!99000x", [false, false, false], [false, true]),
        ("/*!99999x", [false, false, false], [false, true]),
        ("/*!080000 x", [true, true, false], [true, true]),
        ("/*!100000 x", [true, false, true], [true, true]),
        ("/*!100000x", [true, true, true], [false, true]),
        ("/*!199999 x", [true, false, true], [true, true]),
        ("/*!200000 x", [true, false, false], [true, true]),
        ("/*m!x", [false, false, true], [false, true]),
        ("/*m!50700x", [false, false, true], [false, true]),
        ("/*m!99999x", [false, false, true], [false, true]),
    ] {
        let comment = |server| Versioned::at(text.as_bytes(), 0, server);
        let found = SERVERS.map(|server| comment(server).is_some_and(|it| server.may_execute(&it)));
        assert_eq!(found, executes, "{text}");
        let met = Met::default();
        met.note(&comment(Server::MySql).unwrap());
        assert_eq!([met.spaced.get(), met.mariadb.get()], read, "{text}");
        // What was met stays.
        met.note(&Versioned::at(b"/*!x", 0, Server::MySql).unwrap());
        assert_eq!([met.spaced.get(), met.mariadb.get()], read, "{text}");
    }
}

/// One server never mixes the versions, so what only a mixture reads is no
/// statement, and what one version reads is one.
#[test]
fn each_version_is_read_by_itself() {
    let refused = refused_as_read;
    for text in [
        "1; insert/*!80100 x*//*!80000 users*/ values (1)",
        "1; insert/*!80046 x*//*!80045 users*/ values (1)",
        "1; insert/*!800451users*/ values (1)",
        "1; insert/*!500users*/ values (1)",
        "1; insert/*!0500001users*/ values (1)",
        // A sixth digit, as MySQL reads it from 8.1 on.
        "1; insert users/*!080000 values*/ (1)",
        "1; insert/*!100000 into*/ users/*!80000 values*/ (1)",
        "1; insert/*!99999 /* */ x*/users values (1)",
        "1; insert/*!99999 /*a*//*b*/ x*/users values (1)",
        "1; insert/*!99999 a*//*!99999 b*//*!99999 c*//*!99999 d*//*!99999 e*/ u/*!80000 values*/ (1)",
        "1; select/*!50000 distinct*/ name x from users",
        "1; insert/*!80000 users*//*!50000*/ /*!80000 values (1)*/",
        "union/*!99999 /* */ x*/select 1",
        // The option and the parts beside a comment that is executed.
        "1; insert/*!50000 users*/ table x",
        "1; select /*!50000 name*/ x from users",
        "1; select /*!50000 all*/ name from users",
        "1; select name /*!50000 =*/ (select 1)",
        "1; update users join x on 1/*;*/ set id = 1",
        "1; update users join x on 1 # ;\n set id = 1",
        "1; select name#\nfrom users",
        "1; select -- x\nname from users",
        "1; select name /*x*/, id /*x*/ from users",
    ] {
        assert!(refused(text), "{text}");
    }
    for text in [
        "1; insert/*!80100 values*//*!100000 users*/ (1)",
        "1; insert/*!99999 users values (1)",
        "1; select -- x\nname",
        "1; insert users/*!50000 below*/",
    ] {
        assert!(!refused(text), "{text}");
    }
}

/// A skipped comment holds comments, which hold none, and what is searched for
/// its end is paid for.
#[test]
fn a_skipped_comment_ends_behind_those_in_it() {
    let behind = |text: &str| {
        let separators = Separators::of(text.as_bytes(), 0);
        let budget = Budget::endless();
        let source = Source::new(text.as_bytes(), &separators, Dialect::MySql, &budget);
        (source.behind_skipped(0), budget.taken())
    };
    assert_eq!(behind("ab*/c"), (4, 2 + START));
    assert_eq!(behind("a/*b*/c*/d"), (9, 1 + 1 + 1 + 3 * START));
    assert_eq!(behind("/*/**/*/d"), (8, 2 + 3 * START));
    // Without an end, it is the end of the text.
    assert_eq!(behind("abc"), (3, 3 + START));
    assert_eq!(behind("/*abc"), (5, 3 + 2 * START));
}

#[test]
fn the_digits_that_are_read_are_paid_for() {
    let taken = |text: &str, read: &dyn Fn(Source<'_>)| {
        let separators = Separators::of(text.as_bytes(), 0);
        let budget = Budget::endless();
        read(Source::new(
            text.as_bytes(),
            &separators,
            Dialect::MySql,
            &budget,
        ));
        budget.taken()
    };
    let number = |source: Source<'_>| {
        source.dropped_number(0);
    };
    assert_eq!(taken("12.5 x", &number), "12.5".len() + START);
    let content = |source: Source<'_>| {
        source.executable_content(0);
    };
    assert_eq!(taken("/*!50000 x*/", &content), "50000".len() + START);
}
