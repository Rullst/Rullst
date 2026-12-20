//! SQLite: `BEGIN IMMEDIATE` sign-ins, so the per-account limit is exact.

use super::SessionRegistryError;
use super::sql::{Dialect, Statements, backend};
use sqlx::Sqlite;

impl Dialect for Sqlite {
    const STATEMENTS: Statements = Statements {
        begin: "BEGIN IMMEDIATE",
        schema: &[
            "CREATE TABLE IF NOT EXISTS rullst_auth_sessions (token_hash TEXT PRIMARY KEY NOT NULL CHECK (length(token_hash) = 64), public_id TEXT NOT NULL CHECK (length(public_id) = 22), user_id INTEGER NOT NULL, created_at INTEGER NOT NULL, last_seen_at INTEGER NOT NULL, expires_at INTEGER NOT NULL, browser TEXT NOT NULL, platform TEXT NOT NULL)",
            "CREATE INDEX IF NOT EXISTS rullst_auth_sessions_user ON rullst_auth_sessions (user_id, last_seen_at)",
            "CREATE INDEX IF NOT EXISTS rullst_auth_sessions_expiry ON rullst_auth_sessions (expires_at)",
        ],
        probe: "SELECT COUNT(*) FROM rullst_auth_sessions WHERE 1 = 0",
        prune_user: "DELETE FROM rullst_auth_sessions WHERE user_id = ? AND expires_at < ?",
        count_user: "SELECT COUNT(*) FROM rullst_auth_sessions WHERE user_id = ?",
        oldest_user: "SELECT token_hash FROM rullst_auth_sessions WHERE user_id = ? ORDER BY last_seen_at, created_at, token_hash LIMIT ?",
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

    // SQLx's SQLite driver rolls back a `BEGIN` nobody acknowledged.
    const BEGIN_IN_TASK: bool = false;

    // SQLite compares identifiers without case. `REFERENCES users` without a
    // column names the parent's primary key, which the list reports as NULL.
    const ACCOUNTS_KEY: &'static str = "SELECT COUNT(*) FROM pragma_foreign_key_list('rullst_auth_sessions') AS f WHERE f.\"from\" = 'user_id' AND f.\"table\" = ?1 COLLATE NOCASE AND f.on_delete = 'CASCADE' AND (f.\"to\" = ?2 COLLATE NOCASE OR (f.\"to\" IS NULL AND (SELECT COUNT(*) FROM pragma_table_info(?1) WHERE pk > 0) = 1 AND EXISTS (SELECT 1 FROM pragma_table_info(?1) WHERE pk = 1 AND name = ?2 COLLATE NOCASE)))";
    fn schema_with_accounts_table(table: &str, column: &str) -> Vec<String> {
        let mut statements = Vec::with_capacity(Self::STATEMENTS.schema.len());
        statements.push(format!(
            "CREATE TABLE IF NOT EXISTS rullst_auth_sessions (token_hash TEXT PRIMARY KEY NOT NULL CHECK (length(token_hash) = 64), public_id TEXT NOT NULL CHECK (length(public_id) = 22), user_id INTEGER NOT NULL REFERENCES \"{table}\" (\"{column}\") ON DELETE CASCADE, created_at INTEGER NOT NULL, last_seen_at INTEGER NOT NULL, expires_at INTEGER NOT NULL, browser TEXT NOT NULL, platform TEXT NOT NULL)"
        ));
        statements.extend(
            Self::STATEMENTS.schema[1..]
                .iter()
                .map(|statement| (*statement).to_owned()),
        );
        statements
    }

    fn rows_affected(result: &Self::QueryResult) -> u64 {
        result.rows_affected()
    }

    // SQLite has no roles or privileges.
    fn refused(_: sqlx::Error) -> SessionRegistryError {
        SessionRegistryError::Unavailable
    }
}

backend!(Sqlite);
