//! Which comments each server reads as SQL, as MySQL 8.0 and MariaDB 11.3 do.

use super::super::budget::{Budget, refused_as_read};
use super::super::separators::Separators;
use super::*;

/// The version of a comment and its content, for one server.
fn read(text: &str, server: Server) -> Option<(u32, &str)> {
    let comment = Versioned::at(text.as_bytes(), 0, server)?;
    Some((comment.version, &text[comment.content..]))
}

#[test]
fn a_version_has_five_digits_or_six_for_mariadb() {
    for (text, mysql, mariadb) in [
        ("/*!x", (0, "x"), (0, "x")),
        ("/*!5000x", (0, "5000x"), (0, "5000x")),
        ("/*!50001x", (50_001, "x"), (50_001, "x")),
        ("/*!050001x", (5_000, "1x"), (50_001, "x")),
        ("/*!1002003x", (10_020, "03x"), (100_200, "3x")),
        ("/*m!100200x", (10_020, "0x"), (100_200, "x")),
    ] {
        assert_eq!(read(text, Server::MySql), Some(mysql), "{text}");
        assert_eq!(read(text, Server::MariaDb), Some(mariadb), "{text}");
    }
    for text in ["/*x", "/* !x", "/*mx", "!", ""] {
        assert_eq!(read(text, Server::MySql), None, "{text}");
    }
}

#[test]
fn some_versions_are_for_one_server_only() {
    for (text, mysql, mariadb) in [
        ("/*!x", true, true),
        ("/*!50699x", true, true),
        ("/*!50700x", true, false),
        ("/*!98999x", true, false),
        ("/*!99000x", false, false),
        ("/*!99999x", false, false),
        ("/*!100000x", true, true),
        ("/*!199999x", true, true),
        ("/*!200000x", true, false),
        ("/*m!x", false, true),
        ("/*m!50700x", false, true),
        ("/*m!99999x", false, true),
    ] {
        let executes = |server: Server| {
            Versioned::at(text.as_bytes(), 0, server)
                .is_some_and(|comment| server.may_execute(&comment))
        };
        assert_eq!(executes(Server::MySql), mysql, "{text}");
        assert_eq!(executes(Server::MariaDb), mariadb, "{text}");
        let apart = Versioned::at(text.as_bytes(), 0, Server::MySql).map(|comment| comment.apart);
        assert_eq!(apart, Some(!matches!(text, "/*!x" | "/*!50699x")), "{text}");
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
    assert_eq!(behind("ab*/c"), (4, 3));
    assert_eq!(behind("a/*b*/c*/d"), (9, 2 + 2 + 2));
    assert_eq!(behind("/*/**/*/d"), (8, 1 + 3 + 1));
    // Without an end, it is the end of the text.
    assert_eq!(behind("abc"), (3, 4));
    assert_eq!(behind("/*abc"), (5, 1 + 4));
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
    assert_eq!(taken("12.5 x", &number), "12.5".len());
    let content = |source: Source<'_>| {
        source.executable_content(0);
    };
    assert_eq!(taken("/*!50000 x*/", &content), "50000".len());
}
