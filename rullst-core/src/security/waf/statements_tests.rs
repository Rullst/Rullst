//! Each form of the table as the servers write it, and the sentences beside.

use super::super::Ruleset;
use super::super::budget::refused_as_read;
use super::super::text::contains_malicious_pattern;
use super::*;

/// What the 13.1 rules add, behind a `;`.
const ADDED: &[&str] = &[
    // An option before the word that the detector waits for.
    "delete low_priority quick ignore from users",
    "insert ignore into users values (1)",
    "insert high_priority into users values (1)",
    "insert or replace into users values (1)",
    "insert or rollback into users values (1)",
    "replace into users values (1)",
    "replace delayed into users values (1)",
    "drop temporary table users",
    "drop foreign table users",
    "drop materialized view users",
    "drop event trigger users",
    "alter online ignore table users add x int",
    "alter foreign table users add x int",
    "alter materialized view users rename to x",
    "alter event trigger users disable",
    "alter sql security invoker view v as select 1",
    "alter definer = x view v as select 1",
    "alter algorithm=merge view v as select 1",
    "create or replace view v as select 1",
    "create or replace function f() returns int return 1",
    "create temporary table t (a int)",
    "create or replace temporary table t (a int)",
    "create global temp table t (a int)",
    "create local temporary view v as select 1",
    "create unlogged table t (a int)",
    "create foreign table t (a int) server s",
    "create virtual table t using fts5 (a)",
    "create materialized view v as select 1",
    "create recursive view v (a) as select 1",
    "create constraint trigger t after insert on users",
    "create temp trigger t after insert on users",
    "create event trigger t on x",
    "create aggregate function f returns int soname 'x'",
    "create sql security definer view v as select 1",
    "create definer=root@localhost view v as select 1",
    "create or replace algorithm = merge view v as select 1",
    "create unique index i on users (a)",
    "create or replace fulltext index i on users (a)",
    "create online spatial index i on users (a)",
    // Without `into`.
    "insert users values (1)",
    "insert users value (1)",
    "insert users values ()",
    "insert users values(default, 'x')",
    "insert users values (id, 'x')",
    "insert users values (id), ('x')",
    "insert users values (now())",
    "insert users values row(1, 2)",
    "insert users (id, name) values (1, 2)",
    "insert users () values ()",
    "insert `the` values (1)",
    "insert x.the values (1)",
    "insert users partition (p0) values (1)",
    "insert low_priority users set name = 'x'",
    "insert users set name := 'x'",
    "insert users select 1, 2",
    "insert users select * from x",
    "insert users select 'x'",
    "insert users select id, name from x",
    "insert users select id a, name as b from x",
    "insert users select null, 2",
    "insert users select user (), 2",
    "insert users select id*1 from x",
    "insert users select id, -1 from x",
    "insert users select sql_no_cache id from x",
    "insert users (id) (select 1)",
    "insert users ((select 1))",
    "insert users with x as (select 1) select 1",
    "insert users (id) table x",
    "insert ignore users table x",
    "insert users () table x on duplicate key update id = 1",
    "replace users values (1)",
    "replace users set id = 1",
    // An option, another name or a joined table before `set`.
    "update low_priority ignore users set id = 1",
    "update or abort users set id = 1",
    "update only users set id = 1",
    "update only (users) set id = 1",
    "update users * set id = 1",
    "update users u set id = 1",
    "update users as u set u.id = 1",
    "update users a set id = 1",
    "update `users` set `name` = 1",
    "update users u set (id, name) = (1, 2)",
    "update users u set id[1] = 2",
    "update users u set id := 2",
    "update users, x set id = 1",
    "update users u, x y set id = 1",
    "update users join x on 1 set id = 1",
    "update users u natural left join x set id = 1",
    "update users straight_join x set id = 1",
    "update users partition (p0) set id = 1",
    "update users use index (i) set id = 1",
    "update users not indexed set id = 1",
    "update (select 1) x, users set id = 1",
    // The tables before `from`.
    "delete users from users",
    "delete quick users from users where 1",
    "delete `users` from users",
    "delete users.* from users",
    "delete users . * from users",
    "delete x.users from users",
    "delete u from users u",
    "delete a from users a",
    "delete u from users as u where 1",
    "delete u from users u use index (i)",
    "delete users, x from users, x",
    "delete x from users, x",
    "delete x from users u, x",
    "delete users from users partition (p0)",
    "delete users from (users)",
    "delete u from (users u)",
    "delete u from users u join x",
    "delete u from x inner join users u",
    "delete u from (select 1) x join users u",
    // A query before the statement.
    "with x as (select 1) delete from users",
    "with recursive x (n) as (select 1) select 1",
    "with x as materialized (select 1) select 1",
    "with x as not materialized ((select 1)) select 1",
    "with x as (values (1)) select 1",
    "with x as (table users) select 1",
    "with x as (delete from users returning 1) select 1",
    "with recursive as (select 1) select 1",
    "with recursive (n) as (select 1) select 1",
    // An option before the columns.
    "select all * from users",
    "select all (select 1)",
    "select all user()",
    "select distinct name from users",
    "select distinct id, name from users",
    "select distinct (name) from users",
    "select distinct name * id from users",
    "select distinct -id from users",
    "select distinct + ~id from users",
    "select distinct 1, name from users",
    "select distinct 'x', name from users",
    "select distinct '', name from users",
    "select distinct name from (select 1) x",
    "select unique user()",
    "select distinct (select 1)",
    "select sql_no_cache name from users",
    "select high_priority 1",
    "select high_priority @a",
    "select distinct sql_big_result 'x'",
    // The other word for `table`.
    "drop tables users",
    "drop temporary tables if exists users, x",
    "truncate only (users)",
    "truncate users, only (x)",
    "truncate users, only x",
    // The rest of the table.
    "insert [users] values (1)",
    "insert 'users' values (1)",
    "insert `us``ers` values (1)",
    "insert ```users` values (1)",
    "update (users u) set id = 1",
    "update users = u set id = 1",
    "delete u from users = u",
    "select distinct u.* from users u",
    "select distinct on (id) name from users",
    "select distinct id = 1 from users",
    "select distinct id::text from users",
    "select user()",
    "select user() from users",
    "select user() as x",
    "select f(id, 2)",
    "select x.f('a')",
    "select distinct f(id) from users",
    "select all f(id)",
    "values row(1, 2)",
    "alter system set x = 1",
    "alter system reset all",
    "create event e on schedule every 1 day do select 1",
    "create or replace event if not exists e on schedule at now() do select 1",
    "create server s foreign data wrapper mysql options (host 'x')",
    "merge into users using x on true when matched then delete",
    "merge into only users u using x y on true when matched then delete",
    "merge into users as u using (select 1) x on true when matched then delete",
    "copy users from program 'x'",
    "copy (select ';' from users) to program 'x'",
    "copy users from program e'x'",
    "do $$ begin end $$",
    "do $a_1$ begin end $a_1$",
    "do language plpgsql $$ begin end $$",
];

/// The `select` and the query that stand in parentheses.
#[test]
fn a_query_in_parentheses_is_one() {
    let refused = refused_as_read;
    for text in [
        "1;(select 1)",
        "1; ( (select 1))",
        "1;(select all f(id))",
        "1;(values row(1))",
        "1;/**/(select 1)",
        "1;(/**/select 1)",
        "1;(with x as (select 1) select 1)",
    ] {
        assert!(refused(text), "{text}");
    }
    for text in [
        "1;(delete users from users)",
        "Look; (select one)",
        "f(); (x)(1)",
    ] {
        assert!(!refused(text), "{text}");
    }
}

/// Ordinary text behind a `;`, which both rule sets pass.
const PASSES: &[&str] = &[
    "delete files from the list",
    "delete files from disk",
    "delete old photos from the album of photos",
    "delete photos from photos of 2019",
    "delete it from your phone",
    "delete history from the browser",
    "delete the user from the group",
    "delete user from user group 3",
    "delete arr[0]",
    "delete files (optional) from disk",
    "insert a value (1 to 10)",
    "insert a value (5)",
    "insert the values (1, 2)",
    "insert correct values (1-10)",
    "insert correct values (see table 2)",
    "insert new values (name, age)",
    "insert new values (name, age), then save",
    "insert new values (it's fine (really))",
    "insert new values (name",
    "insert key values",
    "insert image (optional) and save",
    "insert image (optional) table",
    "insert user select menu",
    "insert a select box from the palette",
    "insert user select menu from the palette",
    "insert user select on/off menu",
    "insert card set",
    "insert card set (optional)",
    "insert text with care",
    "insert data table below",
    "insert(x, 1)",
    "replace the values (old, new)",
    "replace text with values (see below)",
    "replace tabs with spaces",
    "replace(a, b)",
    "update the record set x = 1",
    "update the config and set debug = true",
    "update docs, set x = 1",
    "update docs and set version = 2",
    "update your profile (optional) and set a photo",
    "update users join us",
    "update(x)",
    "drop temporary files",
    "drop tables and chairs",
    "create a unique index card",
    "create or replace the file",
    "create temporary files",
    "create temporary user accounts",
    "create local database backups",
    "create unique users",
    "create definer",
    "alter the table settings",
    "select all files from Downloads",
    "select all (or none)",
    "select all item(s)",
    "select item(s)",
    "select option(b) below",
    "select f() below",
    "select.append(1)",
    "alter system settings",
    "create event for the schedule",
    "create server with a foreign data wrapper",
    "merge into main using squash",
    "merge into main",
    "merge changes",
    "copy files to program 2",
    "copy the text",
    "do $5 of work",
    "do it",
    "values row by row",
    "update (if needed) the set",
    "select all box(es)",
    "select distinct colors from the palette",
    "select all @mentions",
    "select option(b) below",
    "select distinct %s from albums",
    "select distinct photos taken from albums",
    "delete photos from photos album",
    "update photos you set aside: the old ones",
    "select unique @handles",
    "select distinct values (no repeats)",
    "select unique (one per user) names",
    "select distinct",
    "with John as (acting) chair",
    "with care as always",
    "with or without you",
    "with (obj) { x = 1 }",
    "delete arquivos da pasta",
    "insert os valores (1, 2)",
    "insert valores (nome, idade)",
    "update o registro e set x = 1",
    "replace o texto",
];

#[test]
fn the_forms_refuse_only_under_the_13_1_rules() {
    for text in ADDED {
        for text in [format!("1; {text}"), format!("1;{};", text.to_uppercase())] {
            assert!(refused_as_read(&text), "13.1 should refuse: {text:?}");
            assert!(
                !contains_malicious_pattern(&text, Ruleset::V13_0),
                "only 13.1 should refuse: {text:?}"
            );
        }
    }
}

#[test]
fn sentences_beside_them_pass_under_both() {
    for text in PASSES {
        for text in [format!("Open it; {text}"), format!("Open it; {text}.")] {
            for rules in [Ruleset::V13_0, Ruleset::V13_1] {
                assert!(
                    !contains_malicious_pattern(&text, rules),
                    "{rules:?} should pass: {text:?}"
                );
            }
        }
    }
}

/// What is longer than is read is no sentence.
#[test]
fn long_statements_are_refused() {
    let refused = refused_as_read;
    for text in [
        format!("1; delete {}from users", "quick ".repeat(40)),
        format!("1; insert users {}select 1", "(".repeat(40)),
        format!("1; delete u from {}users u", "(".repeat(40)),
        format!("1; delete {}x from y", "x, ".repeat(PARTS)),
        format!("1; delete u from {}x", "x, ".repeat(PARTS)),
        format!("1; update {}x set id = 1", "x, ".repeat(PARTS)),
        format!("1; select distinct {}x", "x, ".repeat(PARTS)),
        format!("1; insert users values (1-2, {})", "x".repeat(VALUE)),
        format!("1; insert users values (1{})", " ".repeat(VALUE)),
        format!(
            "1; update users join x on 1{} set id = 1",
            " and 1".repeat(9)
        ),
        format!(
            "1; update users join x on {} set id = 1",
            "1 and ".repeat(1_000)
        ),
        "1; update users join x on ';' set id = 1".to_owned(),
        r#"1; update users join x on "'" = ";" set id = 1"#.to_owned(),
        "1; delete `a;b`#\n from users".replace("`a;b`", "`u;v`, users"),
    ] {
        assert!(refused(&text), "{text:.80}");
    }
    let text = format!("1; update users join x on {}", "1 and ".repeat(1_000));
    assert!(!refused(&text));
    assert!(!refused("Open it; update users join us; then set x = 1"));
    assert!(!refused(
        "Open it; update users join \"us\"; then set x = 1"
    ));
}

/// The parts are read where they stand, whatever the text starts with and the
/// comments hold.
#[test]
fn the_parts_are_read_in_place() {
    for text in [
        "x; insert users select distinct 1",
        "1; insert users values (x #)\n, 1*2)",
        "1; delete users.*/*!80000 from users*/",
    ] {
        assert!(refused_as_read(text), "13.1 should refuse: {text:?}");
    }
}

/// A comment may stand at every gap, in any form a server reads as one.
#[test]
fn comments_between_the_parts_hide_no_form() {
    for text in ADDED {
        for comment in ["#\n", "-- x\n", "/*x*/", "/*!99999x*/", "/*!50000 */"] {
            for gap in 0..text.matches(' ').count() {
                let at = text.match_indices(' ').nth(gap).map_or(0, |(at, _)| at);
                // A `#` or a comment in quotes is text.
                let text = format!("1;{} {comment}{}", &text[..at], &text[at..]);
                assert!(refused_as_read(&text), "13.1 should refuse: {text:?}");
            }
        }
    }
}
