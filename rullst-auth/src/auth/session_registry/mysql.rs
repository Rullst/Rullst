//! MySQL and MariaDB. Exercised against owned servers by
//! `.github/check-auth-session-registry.py`.
//!
//! The hash and reference columns use a binary ASCII collation, so they
//! compare exactly (MySQL's default collations ignore case). Concurrent
//! sign-ins of one account can briefly pass the per-account limit, by at most
//! their number, as on PostgreSQL.

use super::SessionRegistryError;
use super::repeat::Refusal;
use super::sql::{Dialect, Statements, backend};
use sqlx::MySql;

fn number(error: &sqlx::Error) -> Option<u16> {
    error
        .as_database_error()
        .and_then(|database| database.try_downcast_ref::<sqlx::mysql::MySqlDatabaseError>())
        .map(sqlx::mysql::MySqlDatabaseError::number)
}

impl Dialect for MySql {
    // MySQL has no `OFFSET` without a `LIMIT`; the manual gives this number
    // for "all the rest".
    const STATEMENTS: Statements = Statements {
        begin: "BEGIN",
        schema: &[
            "CREATE TABLE IF NOT EXISTS rullst_auth_sessions (token_hash CHAR(64) CHARACTER SET ascii COLLATE ascii_bin NOT NULL PRIMARY KEY, public_id CHAR(22) CHARACTER SET ascii COLLATE ascii_bin NOT NULL, user_id INT NOT NULL, created_at BIGINT NOT NULL, last_seen_at BIGINT NOT NULL, expires_at BIGINT NOT NULL, browser VARCHAR(16) CHARACTER SET ascii COLLATE ascii_bin NOT NULL, platform VARCHAR(16) CHARACTER SET ascii COLLATE ascii_bin NOT NULL, INDEX rullst_auth_sessions_user (user_id, last_seen_at), INDEX rullst_auth_sessions_expiry (expires_at))",
        ],
        probe: "SELECT COUNT(*) FROM rullst_auth_sessions WHERE 1 = 0",
        prune_user: "DELETE FROM rullst_auth_sessions WHERE user_id = ? AND expires_at < ?",
        oldest_user: "SELECT token_hash FROM rullst_auth_sessions WHERE user_id = ? ORDER BY last_seen_at DESC, created_at DESC, token_hash DESC LIMIT 18446744073709551615 OFFSET ?",
        insert: "INSERT INTO rullst_auth_sessions (token_hash, public_id, user_id, created_at, last_seen_at, expires_at, browser, platform) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        find: "SELECT token_hash, public_id, user_id, created_at, last_seen_at, expires_at, browser, platform FROM rullst_auth_sessions WHERE token_hash = ?",
        touch: "UPDATE rullst_auth_sessions SET last_seen_at = ? WHERE token_hash = ? AND last_seen_at < ?",
        delete_hash: "DELETE FROM rullst_auth_sessions WHERE token_hash = ?",
        delete_token: "DELETE FROM rullst_auth_sessions WHERE user_id = ? AND token_hash = ?",
        delete_reference: "DELETE FROM rullst_auth_sessions WHERE user_id = ? AND public_id = ?",
        delete_others: "DELETE FROM rullst_auth_sessions WHERE user_id = ? AND token_hash <> ?",
        delete_user: "DELETE FROM rullst_auth_sessions WHERE user_id = ?",
        list_user: "SELECT token_hash, public_id, user_id, created_at, last_seen_at, expires_at, browser, platform FROM rullst_auth_sessions WHERE user_id = ? AND expires_at >= ? ORDER BY last_seen_at DESC, created_at DESC, token_hash LIMIT ?",
        expired: "SELECT token_hash FROM rullst_auth_sessions WHERE expires_at < ? ORDER BY expires_at, token_hash LIMIT ?",
    };

    // SQLx's MySQL driver counts a transaction only after its `BEGIN`.
    const BEGIN_IN_TASK: bool = true;

    const CONFIRMS_NONE: bool = true;

    // Table names ignore case under `lower_case_table_names`; columns always.
    const ACCOUNTS_KEY: &'static str = "SELECT COUNT(*) FROM information_schema.REFERENTIAL_CONSTRAINTS c JOIN information_schema.KEY_COLUMN_USAGE k ON k.CONSTRAINT_SCHEMA = c.CONSTRAINT_SCHEMA AND k.CONSTRAINT_NAME = c.CONSTRAINT_NAME AND k.TABLE_NAME = c.TABLE_NAME WHERE c.CONSTRAINT_SCHEMA = DATABASE() AND c.TABLE_NAME = 'rullst_auth_sessions' AND c.DELETE_RULE = 'CASCADE' AND k.COLUMN_NAME = 'user_id' AND k.REFERENCED_TABLE_SCHEMA = DATABASE() AND LOWER(k.REFERENCED_TABLE_NAME) = LOWER(?) AND LOWER(k.REFERENCED_COLUMN_NAME) = LOWER(?)";

    fn schema_with_accounts_table(table: &str, column: &str) -> Vec<String> {
        vec![format!(
            "CREATE TABLE IF NOT EXISTS rullst_auth_sessions (token_hash CHAR(64) CHARACTER SET ascii COLLATE ascii_bin NOT NULL PRIMARY KEY, public_id CHAR(22) CHARACTER SET ascii COLLATE ascii_bin NOT NULL, user_id INT NOT NULL, created_at BIGINT NOT NULL, last_seen_at BIGINT NOT NULL, expires_at BIGINT NOT NULL, browser VARCHAR(16) CHARACTER SET ascii COLLATE ascii_bin NOT NULL, platform VARCHAR(16) CHARACTER SET ascii COLLATE ascii_bin NOT NULL, INDEX rullst_auth_sessions_user (user_id, last_seen_at), INDEX rullst_auth_sessions_expiry (expires_at), CONSTRAINT rullst_auth_sessions_user_id_foreign FOREIGN KEY (user_id) REFERENCES `{table}` (`{column}`) ON DELETE CASCADE)"
        )]
    }

    fn rows_affected(result: &Self::QueryResult) -> u64 {
        result.rows_affected()
    }

    // `ER_LOCK_DEADLOCK`, where InnoDB already rolled the transaction back,
    // and MariaDB's `ER_CHECKREAD` for a row changed since the transaction's
    // snapshot. 1665 is `ER_BINLOG_STMT_MODE_AND_ROW_ENGINE`.
    fn refusal(error: &sqlx::Error) -> Refusal {
        match number(error) {
            Some(1213 | 1020) => Refusal::Conflict,
            Some(1665) => Refusal::Isolation,
            _ => Refusal::Other,
        }
    }

    // MySQL's SQLSTATE of these (42000) is shared with syntax errors, so the
    // error number decides: database (1044), table (1142), column (1143) and
    // specific (1227) access denied.
    fn refused(error: sqlx::Error) -> SessionRegistryError {
        if matches!(number(&error), Some(1044 | 1142 | 1143 | 1227)) {
            SessionRegistryError::PermissionDenied
        } else {
            SessionRegistryError::Unavailable
        }
    }
}

backend!(MySql);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accounts_table_schema_adds_cascading_foreign_key() {
        let statements = MySql::schema_with_accounts_table("accounts", "user_id");
        assert_eq!(statements.len(), 1);
        assert!(statements[0].contains(
            "CONSTRAINT rullst_auth_sessions_user_id_foreign FOREIGN KEY (user_id) REFERENCES `accounts` (`user_id`) ON DELETE CASCADE"
        ));
    }
}
