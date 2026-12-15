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
fn refusals_say_what_to_change() {
    // The word list does not know a function or a column from a statement.
    let replace = refused("SELECT REPLACE(email, '@', ' at ') FROM users");
    assert_eq!(
        replace,
        SqlGuardError::ForbiddenKeyword("replace".to_string())
    );
    assert_eq!(
        replace.to_string(),
        "Keyword `replace` is not permitted in a Studio read-only query. Studio compares bare \
         words with a list and does not parse SQL, so a column or function of that name is \
         refused too; a quoted identifier is accepted."
    );
    assert_eq!(
        refused("SELECT id, release FROM builds"),
        SqlGuardError::ForbiddenKeyword("release".to_string())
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
