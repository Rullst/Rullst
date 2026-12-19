#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::approval::ApprovalSigner;
use super::guard::{MAX_NL_SQL_BYTES, SqlGuardError, validate_read_only_sql};

fn refused(sql: &str) -> SqlGuardError {
    validate_read_only_sql(sql).expect_err(sql)
}

#[test]
fn statements_hidden_by_a_quote_the_scanner_does_not_model_are_refused() {
    use SqlGuardError::{MultipleStatements, NotReadOnly};
    // The error names the first byte the scanner refuses.
    for (hidden, error) in [
        // SQLite reads `[...]` as an identifier, so the quote inside it opens
        // nothing and the statements after it are real.
        (
            "SELECT 1 AS [\"]; COMMIT; DELETE FROM users; SELECT 1 AS [\"]",
            NotReadOnly,
        ),
        (
            "SELECT 1 AS [x'], 2; COMMIT; DELETE FROM users; SELECT 1 AS [']",
            NotReadOnly,
        ),
        (
            "WITH c([\"]) AS (SELECT 1) DELETE FROM users WHERE id IN (SELECT [\"] FROM c) AND 1 IN (SELECT 1)",
            NotReadOnly,
        ),
        // MySQL, and PostgreSQL in `E'...'`, read `\'` as an escaped quote.
        ("SELECT '\\''; DELETE FROM users; SELECT '\\''", NotReadOnly),
        (
            "SELECT '\\'' INTO OUTFILE '/var/lib/mysql-files/x\\''",
            NotReadOnly,
        ),
        (
            "SELECT E'\\'' , pg_read_file('/etc/passwd') , '\\''",
            NotReadOnly,
        ),
        // PostgreSQL reads `$a$...$a$` as a string.
        (
            "SELECT $a$'$a$; DELETE FROM users; SELECT $a$'$a$",
            MultipleStatements,
        ),
        (
            "SELECT $a$'$a$ , pg_read_file('/etc/passwd') , $a$'$a$",
            NotReadOnly,
        ),
    ] {
        assert_eq!(refused(hidden), error, "{hidden}");
    }
}

#[test]
fn each_unmodelled_character_is_refused_inside_and_outside_a_literal() {
    for sql in [
        "SELECT 1 AS [x",
        "SELECT 1 AS x]",
        "SELECT 1 \\ 2",
        "SELECT '['",
        "SELECT ']'",
        "SELECT 'a\\b'",
        "SELECT \"a[b\"",
        "SELECT `a]b`",
        "SELECT\u{0}1",
        "SELECT 'a\u{0}b'",
        "SELECT\u{b}1",
        "SELECT 1\u{7f}",
        "SELECT $$body$$",
        "SELECT $tag$body$tag$",
        "SELECT price$ FROM items",
        "SELECT 1 $",
    ] {
        assert_eq!(refused(sql), SqlGuardError::NotReadOnly, "{sql:?}");
    }
    for sql in [
        "SELECT 'a;b'",
        "SELECT \"a;b\"",
        "SELECT `a;b`",
        "SELECT 1;;",
        "SELECT 1; SELECT 2",
    ] {
        assert_eq!(refused(sql), SqlGuardError::MultipleStatements, "{sql}");
    }
}

#[test]
fn ordinary_read_only_text_is_still_accepted() {
    for (sql, normalized) in [
        ("SELECT 1;", "SELECT 1"),
        ("SELECT $1, $23 FROM items", "SELECT $1, $23 FROM items"),
        ("SELECT 'US$ 5' AS price", "SELECT 'US$ 5' AS price"),
        ("SELECT\t1\nAS n", "SELECT\t1\nAS n"),
        // Non-ASCII text is never part of a keyword, so it hides none.
        ("SELECT preço FROM produtos", "SELECT preço FROM produtos"),
        (
            "SELECT id, \"release\" FROM builds",
            "SELECT id, \"release\" FROM builds",
        ),
    ] {
        assert_eq!(validate_read_only_sql(sql).as_deref(), Ok(normalized));
    }
}

#[test]
fn line_endings_are_canonical_before_the_length_check_and_the_signature() {
    assert_eq!(
        validate_read_only_sql("SELECT 1\r\nAS n").as_deref(),
        Ok("SELECT 1\nAS n")
    );
    assert_eq!(
        validate_read_only_sql("SELECT 1\rAS n\r\n").as_deref(),
        Ok("SELECT 1\nAS n")
    );
    assert_eq!(
        validate_read_only_sql("SELECT 'a\r\nb'\n,\r2").as_deref(),
        Ok("SELECT 'a\nb'\n,\n2")
    );

    // The token is made for the text the page shows (LF) and checked against
    // the text a browser posts back (CRLF).
    let signer = ApprovalSigner::from_key([0x5a_u8; 32]);
    let token = signer
        .sign(&validate_read_only_sql("SELECT 1\nAS n").unwrap())
        .unwrap();
    assert!(signer.verify(&validate_read_only_sql("SELECT 1\r\nAS n").unwrap(), &token));
    assert!(!signer.verify(&validate_read_only_sql("SELECT 1 AS n").unwrap(), &token));

    // A statement at the byte limit stays within it when posted with CRLF.
    let lf = format!("SELECT 1\nAS {}", "n".repeat(MAX_NL_SQL_BYTES - 12));
    assert_eq!(lf.len(), 4096);
    let crlf = lf.replace('\n', "\r\n");
    assert_eq!(crlf.len(), 4097);
    assert_eq!(validate_read_only_sql(&crlf).as_deref(), Ok(lf.as_str()));
}

#[test]
fn keyword_named_functions_and_qualified_columns_are_accepted() {
    for sql in [
        "SELECT REPLACE(email, '@', ' at ') FROM users",
        "SELECT replace(replace(a, 'x', 'y'), 'y', 'z') FROM t",
        "SELECT INSERT(name, 1, 2, 'ab'), TRUNCATE(price, 2) FROM items",
        "SELECT b.release, b.set, b.lock FROM builds b",
        "SELECT builds.release FROM builds WHERE builds.set = 1",
        "SELECT app.builds.release FROM app.builds",
        "SELECT \"b\".release, `b`.set FROM builds AS \"b\"",
        "SELECT t1.into FROM t1",
        "SELECT _t.do FROM _t",
    ] {
        assert_eq!(validate_read_only_sql(sql).as_deref(), Ok(sql), "{sql}");
    }
}

#[test]
fn keywords_that_only_look_qualified_or_called_are_still_refused() {
    use SqlGuardError::ForbiddenKeyword;
    let keyword = |word: &str| ForbiddenKeyword(word.to_string());
    for (sql, word) in [
        // A bare column of that name.
        ("SELECT id, release FROM builds", "release"),
        // Whitespace between the name, the `.` and the word.
        ("SELECT b. release FROM builds b", "release"),
        ("SELECT b .release FROM builds b", "release"),
        // A number's `.`, or a word glued to a number, qualifies nothing.
        ("SELECT 1.into OUTFILE '/tmp/x'", "into"),
        ("SELECT 1e1.into OUTFILE '/tmp/x'", "into"),
        ("SELECT x.1e1.into OUTFILE '/tmp/x'", "into"),
        ("SELECT .into FROM t", "into"),
        // A string literal is not a name.
        ("SELECT 'a'.into FROM t", "into"),
        // A non-ASCII name is not followed through.
        ("SELECT preço.release FROM t", "release"),
        // Only a call of a function name is accepted, written as a call.
        ("SELECT REPLACE (email, 'a', 'b') FROM users", "replace"),
        ("SELECT * FROM t WHERE x IN (SELECT 1) FOR UPDATE", "update"),
        ("SELECT release(1) FROM t", "release"),
        ("SELECT load_file('/etc/passwd')", "load_file"),
        ("SELECT set(1) FROM t", "set"),
        // A qualified word does not hide a bare keyword after it.
        ("SELECT t.release INTO @v FROM t", "into"),
        ("SELECT t.x FROM t LOCK IN SHARE MODE", "lock"),
    ] {
        assert_eq!(refused(sql), keyword(word), "{sql}");
    }
    assert_eq!(refused("SELECT t.for share FROM t"), keyword("for share"));
}

#[test]
fn refusals_say_what_to_change() {
    // The word list does not know a column from a statement.
    let release = refused("SELECT id, release FROM builds");
    assert_eq!(
        release,
        SqlGuardError::ForbiddenKeyword("release".to_string())
    );
    assert_eq!(
        release.to_string(),
        "Keyword `release` is not permitted in a Studio read-only query. Studio compares bare \
         words with a list and does not parse SQL, so a column of that name is refused too: \
         qualify it with its table (`t.release`) or quote it."
    );
    assert_eq!(
        SqlGuardError::MultipleStatements.to_string(),
        "Only a single read-only SELECT statement is permitted; a semicolon is refused anywhere \
         in it, inside a quoted literal too."
    );
    assert_eq!(
        SqlGuardError::NotReadOnly.to_string(),
        "Only single read-only SELECT or WITH ... SELECT queries are allowed, without `[`, `]`, \
         a backslash, a `$` other than a numbered parameter, or control characters, inside a \
         quoted literal too."
    );
}
