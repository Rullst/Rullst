//! Transaction control through [`super::RawQueryBuilder`].

/// The statement `sql` starts with when it would end the transaction it runs
/// in: `COMMIT`, `ROLLBACK`, `END` and `ABORT`, and on MySQL/MariaDB also
/// `BEGIN` and `START`, which commit first. A savepoint statement
/// (`ROLLBACK TO`, and `ROLLBACK WORK/TRANSACTION TO`) does not.
fn ends_transaction(sql: &str, driver: &str) -> Option<&'static str> {
    let sql = skip_comments(sql);
    let mut words = sql
        .split(|character: char| !(character.is_ascii_alphanumeric() || character == '_'))
        .filter(|word| !word.is_empty());
    let first = words.next()?;
    let keyword = ["COMMIT", "ROLLBACK", "END", "ABORT", "BEGIN", "START"]
        .into_iter()
        .find(|keyword| first.eq_ignore_ascii_case(keyword))?;
    match keyword {
        "ROLLBACK" => {
            let to_savepoint = words
                .find(|word| {
                    !word.eq_ignore_ascii_case("WORK") && !word.eq_ignore_ascii_case("TRANSACTION")
                })
                .is_some_and(|word| word.eq_ignore_ascii_case("TO"));
            (!to_savepoint).then_some(keyword)
        }
        // PostgreSQL ignores a nested BEGIN with a warning and SQLite
        // refuses it; `START REPLICA` and the like are not transactions.
        "BEGIN" => (driver == "mysql").then_some(keyword),
        "START" => (driver == "mysql"
            && words
                .next()
                .is_some_and(|word| word.eq_ignore_ascii_case("TRANSACTION")))
        .then_some("START TRANSACTION"),
        _ => Some(keyword),
    }
}

/// `sql` without its leading whitespace and comments.
fn skip_comments(sql: &str) -> &str {
    let mut rest = sql.trim_start();
    loop {
        let after = if let Some(comment) = rest.strip_prefix("--") {
            comment.split_once('\n').map(|(_, after)| after)
        } else if let Some(comment) = rest.strip_prefix("/*") {
            comment.split_once("*/").map(|(_, after)| after)
        } else {
            return rest;
        };
        let Some(after) = after else {
            return "";
        };
        rest = after.trim_start();
    }
}

/// Refuses a raw statement that would end the task's managed transaction
/// behind [`crate::Orm::transaction`]: later statements would commit on their
/// own, and the final commit or rollback would do nothing.
pub(super) fn ensure_transaction_kept(sql: &str) -> Result<(), crate::Error> {
    if !crate::__transaction_access::in_managed_transaction() {
        return Ok(());
    }
    match ends_transaction(sql, crate::Orm::driver()?) {
        None => Ok(()),
        Some(statement) => Err(crate::Error::Validation(format!(
            "a raw {statement} would end the active Orm::transaction behind it; return Ok from the closure to commit or Err to roll back, or use Orm::begin_transaction for a transaction you end yourself"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::ends_transaction;

    #[test]
    fn only_statements_that_end_the_transaction_are_named() {
        for (sql, everywhere) in [
            ("COMMIT", "COMMIT"),
            (" commit work;", "COMMIT"),
            ("ROLLBACK", "ROLLBACK"),
            ("rollback;", "ROLLBACK"),
            ("ROLLBACK WORK", "ROLLBACK"),
            ("ROLLBACK TRANSACTION", "ROLLBACK"),
            ("END", "END"),
            ("abort;", "ABORT"),
            ("-- done\n/* now */ COMMIT", "COMMIT"),
        ] {
            for driver in ["sqlite", "postgres", "mysql"] {
                assert_eq!(ends_transaction(sql, driver), Some(everywhere), "{sql}");
            }
        }
        for sql in [
            "",
            "-- COMMIT",
            "/* COMMIT",
            "ROLLBACK TO mine",
            "ROLLBACK WORK TO SAVEPOINT mine",
            "rollback transaction to savepoint mine",
            "SAVEPOINT mine",
            "RELEASE SAVEPOINT mine",
            "SELECT 1 -- COMMIT",
            "UPDATE jobs SET state = 'COMMIT'",
            "COMMITTED",
            "START REPLICA",
            "START",
        ] {
            for driver in ["sqlite", "postgres", "mysql"] {
                assert_eq!(ends_transaction(sql, driver), None, "{sql}");
            }
        }
        for (sql, statement) in [
            ("BEGIN", "BEGIN"),
            ("start transaction read only", "START TRANSACTION"),
        ] {
            assert_eq!(ends_transaction(sql, "mysql"), Some(statement));
            assert_eq!(ends_transaction(sql, "postgres"), None);
            assert_eq!(ends_transaction(sql, "sqlite"), None);
        }
    }
}
