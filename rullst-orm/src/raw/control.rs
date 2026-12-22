//! Transaction control through [`super::RawQueryBuilder`].

use crate::transaction_health;

/// The statement in `sql` that would end the transaction it runs in, if any:
/// `COMMIT`, `ROLLBACK`, `END`, `ABORT` and PostgreSQL's `PREPARE
/// TRANSACTION`, and on MySQL/MariaDB also `BEGIN` and `START TRANSACTION`,
/// which commit first. A savepoint statement (`ROLLBACK TO`) does not.
///
/// PostgreSQL and MySQL/MariaDB run one statement per call; SQLite runs every
/// statement of the text.
fn ends_transaction(sql: &str, driver: &str) -> Option<&'static str> {
    let mut rest = sql;
    let mut in_trigger = false;
    loop {
        rest = skip_blank(rest, driver);
        while let Some(after) = rest.strip_prefix(';') {
            rest = skip_blank(after, driver);
        }
        if in_trigger {
            // No statement of a trigger body starts with its closing `END`.
            in_trigger = next_word(&mut { rest }, driver) != Some("END".to_string());
        } else if let Some(statement) = control_statement(rest, driver) {
            return Some(statement);
        } else {
            in_trigger = creates_trigger(rest, driver);
        }
        if driver != "sqlite" {
            return None;
        }
        rest = after_statement(rest)?;
    }
}

fn control_statement(mut rest: &str, driver: &str) -> Option<&'static str> {
    let mut next = || next_word(&mut rest, driver);
    let first = next()?;
    match first.as_str() {
        "COMMIT" => Some("COMMIT"),
        "END" => Some("END"),
        "ABORT" => Some("ABORT"),
        "ROLLBACK" => {
            let mut word = next();
            if matches!(word.as_deref(), Some("WORK" | "TRANSACTION")) {
                word = next();
            }
            (word.as_deref() != Some("TO")).then_some("ROLLBACK")
        }
        // PostgreSQL ignores a nested BEGIN with a warning and SQLite refuses
        // it. MariaDB's `BEGIN NOT ATOMIC` opens a compound statement.
        "BEGIN" if driver == "mysql" => (next().as_deref() != Some("NOT")).then_some("BEGIN"),
        // `START REPLICA` and the like are not transactions.
        "START" if driver == "mysql" => {
            (next().as_deref() == Some("TRANSACTION")).then_some("START TRANSACTION")
        }
        "PREPARE" if driver == "postgres" => {
            (next().as_deref() == Some("TRANSACTION")).then_some("PREPARE TRANSACTION")
        }
        _ => None,
    }
}

/// `CREATE [TEMP|TEMPORARY] TRIGGER`, whose body holds statements.
fn creates_trigger(mut rest: &str, driver: &str) -> bool {
    if next_word(&mut rest, driver).as_deref() != Some("CREATE") {
        return false;
    }
    let mut word = next_word(&mut rest, driver);
    if matches!(word.as_deref(), Some("TEMP" | "TEMPORARY")) {
        word = next_word(&mut rest, driver);
    }
    word.as_deref() == Some("TRIGGER")
}

/// The next word of `rest` in upper case, past blanks and comments; `None`
/// when something else follows.
fn next_word(rest: &mut &str, driver: &str) -> Option<String> {
    let text = skip_blank(rest, driver);
    let end = text
        .find(|character: char| !(character.is_ascii_alphanumeric() || character == '_'))
        .unwrap_or(text.len());
    let (word, after) = text.split_at(end);
    *rest = after;
    (!word.is_empty()).then(|| word.to_ascii_uppercase())
}

/// `sql` without its leading whitespace and comments. MySQL/MariaDB run the
/// content of `/*! */` and `/*M! */`, so only the opening is dropped there.
fn skip_blank<'a>(sql: &'a str, driver: &str) -> &'a str {
    let mut rest = sql.trim_start();
    loop {
        let after = if driver == "mysql"
            && let Some(code) = rest.strip_prefix("/*!").or(rest.strip_prefix("/*M!"))
        {
            code.trim_start_matches(|character: char| character.is_ascii_digit())
        } else if rest.starts_with("--") || (driver == "mysql" && rest.starts_with('#')) {
            rest.split_once('\n').map_or("", |(_, after)| after)
        } else if let Some(comment) = rest.strip_prefix("/*") {
            after_comment(comment, driver == "postgres")
        } else {
            return rest;
        };
        rest = after.trim_start();
    }
}

/// The text after a block comment whose opening was dropped. PostgreSQL
/// comments nest.
fn after_comment(mut rest: &str, nested: bool) -> &str {
    let mut depth = 1;
    loop {
        let Some((before, after)) = rest.split_once("*/") else {
            return "";
        };
        if nested && let Some((_, inner)) = before.split_once("/*") {
            depth += 1;
            rest = &rest[rest.len() - after.len() - 2 - inner.len()..];
            continue;
        }
        depth -= 1;
        if depth == 0 {
            return after;
        }
        rest = after;
    }
}

/// The text after the first `;` that ends a SQLite statement, which is not
/// inside a quoted name, a string or a comment.
fn after_statement(sql: &str) -> Option<&str> {
    let mut rest = sql;
    loop {
        let at = rest.find([';', '\'', '"', '`', '[', '-', '/'])?;
        let found = &rest[at..];
        let after = &found[1..];
        rest = match found.as_bytes()[0] {
            b';' => return Some(after),
            b'[' => after.split_once(']')?.1,
            b'-' if after.starts_with('-') => after.split_once('\n')?.1,
            b'/' if after.starts_with('*') => after_comment(&after[1..], false),
            b'-' | b'/' => after,
            // A doubled quote closes and opens the text again.
            quote => after.split_once(char::from(quote))?.1,
        };
    }
}

/// Called before a raw statement is sent. Inside a managed transaction it
/// returns the statement that would end the transaction, or with
/// [`crate::Orm::set_strict_transactions`] refuses it: later statements would
/// commit on their own, and the final commit or rollback would do nothing.
pub(super) fn check(sql: &str) -> Result<Option<&'static str>, crate::Error> {
    if !crate::__transaction_access::in_managed_transaction() {
        return Ok(None);
    }
    decide(
        ends_transaction(sql, crate::Orm::driver()?),
        transaction_health::is_strict(),
    )
}

fn decide(
    statement: Option<&'static str>,
    strict: bool,
) -> Result<Option<&'static str>, crate::Error> {
    match statement {
        Some(statement) if strict => {
            transaction_health::refuse(statement);
            Err(crate::Error::Validation(format!(
                "a raw {statement} would end the active Orm::transaction behind it, so it was not sent and the transaction will not commit; return Ok from the closure to commit or Err to roll back, or use Orm::begin_transaction for a transaction you end yourself"
            )))
        }
        statement => Ok(statement),
    }
}

/// Called after the statement that [`check`] named has succeeded.
pub(super) fn applied(statement: Option<&'static str>) {
    if let Some(statement) = statement {
        transaction_health::ended_by_application(statement);
    }
}

#[cfg(test)]
#[path = "control_tests.rs"]
mod tests;
