//! The registry's SQL, shared by every database: one generic implementation
//! over the per-database statements of `sqlite.rs`, `postgres.rs` and
//! `mysql.rs`.

use super::SessionRegistryError;
use super::repeat::{Refusal, repeat};
use sqlx::{ColumnIndex, Database, Decode, Encode, Executor, IntoArguments, Pool, Type};
use std::marker::PhantomData;

/// The statements of one database. Placeholders follow its dialect; every
/// statement binds its values in the order its comment gives.
pub(crate) struct Statements {
    /// Starts the write transaction of a sign-in.
    pub(crate) begin: &'static str,
    /// Creates the table and its indexes when they are missing.
    pub(crate) schema: &'static [&'static str],
    /// Reads nothing; fails when the table is missing.
    pub(crate) probe: &'static str,
    /// `user_id`, `now`: deletes the account's expired sessions.
    pub(crate) prune_user: &'static str,
    /// `user_id`, `kept`: the account's sessions except the `kept` most
    /// recently used.
    pub(crate) oldest_user: &'static str,
    /// `token_hash`, `public_id`, `user_id`, `created_at`, `last_seen_at`,
    /// `expires_at`, `browser`, `platform`.
    pub(crate) insert: &'static str,
    /// `token_hash`: the session row.
    pub(crate) find: &'static str,
    /// `last_seen_at`, `token_hash`, `last_seen_at`: moves the last-seen
    /// hour forward.
    pub(crate) touch: &'static str,
    /// `token_hash`: deletes one session.
    pub(crate) delete_hash: &'static str,
    /// `user_id`, `token_hash`: deletes one session of the account.
    pub(crate) delete_token: &'static str,
    /// `user_id`, `public_id`: deletes one session by its reference.
    pub(crate) delete_reference: &'static str,
    /// `user_id`, `token_hash`: deletes every other session of the account.
    pub(crate) delete_others: &'static str,
    /// `user_id`: deletes every session of the account.
    pub(crate) delete_user: &'static str,
    /// `user_id`, `now`, `limit`: the account's live sessions, most recently
    /// used first.
    pub(crate) list_user: &'static str,
    /// `now`, `limit`: expired sessions, oldest expiry first.
    pub(crate) expired: &'static str,
}

/// A row to insert.
pub struct NewRow {
    pub(crate) token_hash: String,
    pub(crate) public_id: String,
    pub(crate) user_id: i32,
    pub(crate) created_at: i64,
    pub(crate) last_seen_at: i64,
    pub(crate) expires_at: i64,
    pub(crate) browser: &'static str,
    pub(crate) platform: &'static str,
}

/// A stored row: `token_hash`, `public_id`, `user_id`, `created_at`,
/// `last_seen_at`, `expires_at`, `browser`, `platform`.
pub(crate) type StoredRow = (String, String, i32, i64, i64, i64, String, String);

pub(crate) fn validate_sql_identifier(
    value: &str,
    field: &'static str,
) -> Result<(), SessionRegistryError> {
    let bytes = value.as_bytes();
    let Some(&first) = bytes.first() else {
        return Err(SessionRegistryError::InvalidInput(field));
    };
    if bytes.len() > 63
        || !(first.is_ascii_alphabetic() || first == b'_')
        || !bytes
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
    {
        return Err(SessionRegistryError::InvalidInput(field));
    }
    Ok(())
}

pub(crate) mod sealed {
    use super::{NewRow, SessionRegistryError, StoredRow};
    use sqlx::Pool;
    use std::future::Future;

    /// The per-database operations behind
    /// [`SessionRegistry`](super::super::SessionRegistry).
    pub trait Backend: sqlx::Database {
        fn prepare(
            pool: &Pool<Self>,
        ) -> impl Future<Output = Result<(), SessionRegistryError>> + Send;

        fn prepare_with_accounts_table(
            pool: &Pool<Self>,
            table: String,
            column: String,
        ) -> impl Future<Output = Result<(), SessionRegistryError>> + Send;

        fn probe(
            pool: &Pool<Self>,
        ) -> impl Future<Output = Result<(), SessionRegistryError>> + Send;

        fn verify_accounts_table(
            pool: &Pool<Self>,
            table: String,
            column: String,
        ) -> impl Future<Output = Result<(), SessionRegistryError>> + Send;

        fn delete_user_on(
            connection: &mut <Self as sqlx::Database>::Connection,
            user_id: i32,
        ) -> impl Future<Output = Result<u64, SessionRegistryError>> + Send;

        fn insert(
            pool: &Pool<Self>,
            row: NewRow,
            per_user: u32,
        ) -> impl Future<Output = Result<(), SessionRegistryError>> + Send;

        fn find(
            pool: &Pool<Self>,
            token_hash: &str,
        ) -> impl Future<Output = Result<Option<StoredRow>, SessionRegistryError>> + Send;

        fn touch(
            pool: &Pool<Self>,
            token_hash: &str,
            last_seen_at: i64,
        ) -> impl Future<Output = Result<(), SessionRegistryError>> + Send;

        fn delete_token(
            pool: &Pool<Self>,
            user_id: i32,
            token_hash: &str,
        ) -> impl Future<Output = Result<u64, SessionRegistryError>> + Send;

        fn delete_reference(
            pool: &Pool<Self>,
            user_id: i32,
            public_id: &str,
        ) -> impl Future<Output = Result<u64, SessionRegistryError>> + Send;

        fn delete_others(
            pool: &Pool<Self>,
            user_id: i32,
            keep_hash: &str,
        ) -> impl Future<Output = Result<u64, SessionRegistryError>> + Send;

        fn delete_user(
            pool: &Pool<Self>,
            user_id: i32,
        ) -> impl Future<Output = Result<u64, SessionRegistryError>> + Send;

        fn list(
            pool: &Pool<Self>,
            user_id: i32,
            now: i64,
            limit: u32,
        ) -> impl Future<Output = Result<Vec<StoredRow>, SessionRegistryError>> + Send;

        fn purge(
            pool: &Pool<Self>,
            now: i64,
            limit: u32,
        ) -> impl Future<Output = Result<u64, SessionRegistryError>> + Send;
    }
}

/// A database the registry stores sessions in: SQLite
/// (`session-registry-sqlite`), PostgreSQL (`session-registry-postgres`) or
/// MySQL/MariaDB (`session-registry-mysql`).
///
/// Sealed: the per-database SQL is crate-private.
pub trait SessionDatabase: sealed::Backend {}

/// How one database reports affected rows; `sqlx` has no common accessor.
pub(crate) trait Dialect: Database {
    const STATEMENTS: Statements;

    /// Whether the `BEGIN` of a transaction runs in its own task, so that a
    /// cancelled caller cannot leave the connection inside it (see
    /// [`super::begin`]): only where SQLx's driver needs it.
    const BEGIN_IN_TASK: bool;

    /// Whether a revocation that deleted nothing looks for the sessions
    /// again: MariaDB can answer a DELETE that `KILL QUERY` or
    /// `max_statement_time` stopped with zero rows and no error.
    const CONFIRMS_NONE: bool = false;

    /// `table`, `column`: counts the foreign keys from
    /// `rullst_auth_sessions.user_id` to that column with `ON DELETE
    /// CASCADE`, read from the database's catalog.
    const ACCOUNTS_KEY: &'static str;

    fn schema_with_accounts_table(table: &str, column: &str) -> Vec<String>;

    fn rows_affected(result: &Self::QueryResult) -> u64;

    /// Whether `error` asks to run the same statements again.
    fn refusal(_: &sqlx::Error) -> Refusal {
        Refusal::Other
    }

    /// `error` as the builder of
    /// [`with_accounts_table`](super::SessionRegistry::with_accounts_table)
    /// reports it: [`SessionRegistryError::PermissionDenied`] when the role
    /// lacks a privilege, else `Unavailable`.
    fn refused(error: sqlx::Error) -> SessionRegistryError;
}

/// `error` as [`SessionRegistryError::Unavailable`], after logging its
/// secret-free class (see [`super::cause`]).
pub(crate) fn unavailable(error: sqlx::Error) -> SessionRegistryError {
    let cause = super::cause::StorageCause::of(&error);
    tracing::warn!(
        target: "rullst_auth::session_registry",
        error_kind = cause.kind,
        error_code = cause.code.as_deref(),
        io_error_kind = cause.io.map(tracing::field::debug),
        "session storage is unavailable"
    );
    SessionRegistryError::Unavailable
}

/// The answer to a revocation, from what `Ops::delete_on` found.
fn confirmed(deleted: Option<u64>) -> Result<u64, SessionRegistryError> {
    deleted.ok_or_else(|| {
        tracing::warn!(
            target: "rullst_auth::session_registry",
            "the database did not delete the revoked sessions"
        );
        SessionRegistryError::Unavailable
    })
}

/// The query that counts what `statement`, a `DELETE`, left: only for a
/// database that `confirms_none`, after a `DELETE` of no rows. It is a locking
/// read, which sees what the `DELETE` would delete now, also inside a caller's
/// transaction with an older snapshot.
fn count_of_left(statement: &str, confirms_none: bool, deleted: u64) -> Option<String> {
    let rows = statement.strip_prefix("DELETE ")?;
    (confirms_none && deleted == 0).then(|| format!("SELECT COUNT(*) {rows} FOR UPDATE"))
}

/// What a `DELETE` of no rows did when `left` sessions are stored after it:
/// zero deleted, or `None` when it should have deleted some.
fn deleted_none(left: i64) -> Option<u64> {
    (left == 0).then_some(0)
}

/// The generic implementation, instantiated by each database's `Backend`.
pub(crate) struct Ops<DB>(PhantomData<DB>);

impl<DB> Ops<DB>
where
    DB: Dialect,
    for<'c> &'c mut <DB as Database>::Connection: Executor<'c, Database = DB>,
    <DB as Database>::Arguments: IntoArguments<DB>,
    i32: Type<DB> + for<'q> Encode<'q, DB> + for<'r> Decode<'r, DB>,
    i64: Type<DB> + for<'q> Encode<'q, DB> + for<'r> Decode<'r, DB>,
    String: Type<DB> + for<'q> Encode<'q, DB> + for<'r> Decode<'r, DB>,
    usize: ColumnIndex<<DB as Database>::Row>,
{
    const SQL: Statements = DB::STATEMENTS;

    /// Runs the schema statements in one transaction, reporting a failed
    /// statement with `failed`. With `accounts`, the foreign key is checked
    /// right after `CREATE TABLE`, so a refused table gets no index either
    /// (MySQL creates its indexes in that statement).
    async fn run_schema(
        pool: &Pool<DB>,
        statements: Vec<String>,
        accounts: Option<(&str, &str)>,
        failed: fn(sqlx::Error) -> SessionRegistryError,
    ) -> Result<(), SessionRegistryError> {
        let mut transaction = super::begin::begin(pool, None, None)
            .await
            .map_err(unavailable)?;
        for statement in statements {
            let creates_table = statement.starts_with("CREATE TABLE");
            sqlx::query::<DB>(sqlx::AssertSqlSafe(statement))
                .execute(&mut *transaction)
                .await
                .map_err(failed)?;
            if let Some((table, column)) = accounts.filter(|_| creates_table) {
                // `CREATE TABLE IF NOT EXISTS` keeps a table created without
                // the key.
                Self::check_accounts_key(&mut transaction, table, column).await?;
            }
        }
        transaction.commit().await.map_err(failed)
    }

    pub(crate) async fn prepare(pool: &Pool<DB>) -> Result<(), SessionRegistryError> {
        let statements = Self::SQL
            .schema
            .iter()
            .map(|statement| (*statement).to_owned())
            .collect();
        Self::run_schema(pool, statements, None, unavailable).await
    }

    pub(crate) async fn prepare_with_accounts_table(
        pool: &Pool<DB>,
        table: String,
        column: String,
    ) -> Result<(), SessionRegistryError> {
        validate_sql_identifier(&table, "accounts table")?;
        validate_sql_identifier(&column, "accounts column")?;
        let statements = DB::schema_with_accounts_table(&table, &column);
        Self::run_schema(pool, statements, Some((&table, &column)), DB::refused).await
    }

    pub(crate) async fn probe(pool: &Pool<DB>) -> Result<(), SessionRegistryError> {
        sqlx::query_as::<DB, (i64,)>(Self::SQL.probe)
            .fetch_one(pool)
            .await
            .map(|_| ())
            .map_err(unavailable)
    }

    pub(crate) async fn delete_user_on(
        connection: &mut <DB as Database>::Connection,
        user_id: i32,
    ) -> Result<u64, SessionRegistryError> {
        let deleted = Self::delete_on(connection, Self::SQL.delete_user, user_id, None).await;
        confirmed(deleted.map_err(unavailable)?)
    }

    /// Prunes the account's expired sessions on its own, then evicts its
    /// least recently used ones down to `per_user - 1` and inserts `row` in
    /// one transaction.
    ///
    /// The prune commits first because, under InnoDB's REPEATABLE READ, a
    /// `DELETE` by `user_id` that matches no row takes a gap lock on the
    /// `(user_id, last_seen_at)` index. Two first sign-ins in the same gap
    /// (new accounts) would each hold it and then wait for the other's
    /// insert: a deadlock. Pruning first changes no result: no row inserted
    /// in between can have expired before `created_at`.
    ///
    /// Other concurrent sign-ins and revocations can still be refused as a
    /// conflict; both steps are repeated then (see [`super::repeat`]).
    pub(crate) async fn insert(
        pool: &Pool<DB>,
        row: NewRow,
        per_user: u32,
    ) -> Result<(), SessionRegistryError> {
        repeat(DB::refusal, |_| async {
            sqlx::query::<DB>(Self::SQL.prune_user)
                .bind(row.user_id)
                .bind(row.created_at)
                .execute(pool)
                .await
        })
        .await
        .map_err(unavailable)?;
        repeat(DB::refusal, |before| {
            Self::insert_once(pool, before, &row, per_user)
        })
        .await
        .map_err(unavailable)
    }

    /// One attempt of [`insert`](Self::insert)'s transaction.
    async fn insert_once(
        pool: &Pool<DB>,
        before: Option<&'static str>,
        row: &NewRow,
        per_user: u32,
    ) -> Result<(), sqlx::Error> {
        let mut transaction = super::begin::begin(pool, before, Some(Self::SQL.begin)).await?;
        match Self::insert_on(&mut transaction, row, per_user).await {
            Ok(()) => transaction.commit().await,
            Err(error) => {
                transaction.rollback().await?;
                Err(error)
            }
        }
    }

    /// The statements of [`insert`](Self::insert)'s transaction.
    async fn insert_on(
        connection: &mut <DB as Database>::Connection,
        row: &NewRow,
        per_user: u32,
    ) -> Result<(), sqlx::Error> {
        // One statement: at READ COMMITTED a count and a list read apart can
        // disagree, and too many sessions would be evicted.
        let oldest: Vec<(String,)> = sqlx::query_as::<DB, (String,)>(Self::SQL.oldest_user)
            .bind(row.user_id)
            .bind(i64::from(per_user) - 1)
            .fetch_all(&mut *connection)
            .await?;
        for (token_hash,) in oldest {
            sqlx::query::<DB>(Self::SQL.delete_hash)
                .bind(token_hash)
                .execute(&mut *connection)
                .await?;
        }
        sqlx::query::<DB>(Self::SQL.insert)
            .bind(row.token_hash.clone())
            .bind(row.public_id.clone())
            .bind(row.user_id)
            .bind(row.created_at)
            .bind(row.last_seen_at)
            .bind(row.expires_at)
            .bind(row.browser.to_owned())
            .bind(row.platform.to_owned())
            .execute(connection)
            .await?;
        Ok(())
    }

    pub(crate) async fn find(
        pool: &Pool<DB>,
        token_hash: &str,
    ) -> Result<Option<StoredRow>, SessionRegistryError> {
        sqlx::query_as::<DB, StoredRow>(Self::SQL.find)
            .bind(token_hash.to_owned())
            .fetch_optional(pool)
            .await
            .map_err(unavailable)
    }

    pub(crate) async fn touch(
        pool: &Pool<DB>,
        token_hash: &str,
        last_seen_at: i64,
    ) -> Result<(), SessionRegistryError> {
        sqlx::query::<DB>(Self::SQL.touch)
            .bind(last_seen_at)
            .bind(token_hash.to_owned())
            .bind(last_seen_at)
            .execute(pool)
            .await
            .map(|_| ())
            .map_err(unavailable)
    }

    async fn delete(
        pool: &Pool<DB>,
        statement: &'static str,
        user_id: i32,
        text: Option<&str>,
    ) -> Result<u64, SessionRegistryError> {
        // Sessions can be left by a DELETE that did not run, or by a sign-in
        // between the DELETE and the look after it: delete again before
        // reporting it.
        let mut deleted = None;
        for _ in 0..3 {
            deleted = repeat(DB::refusal, |_| async {
                Self::delete_on(&mut *pool.acquire().await?, statement, user_id, text).await
            })
            .await
            .map_err(unavailable)?;
            if deleted.is_some() {
                break;
            }
        }
        confirmed(deleted)
    }

    /// Runs one of the `DELETE` statements of a revocation: how many sessions
    /// it deleted, or `None` when it deleted none although some are stored
    /// (see [`Dialect::CONFIRMS_NONE`]).
    async fn delete_on(
        connection: &mut <DB as Database>::Connection,
        statement: &'static str,
        user_id: i32,
        text: Option<&str>,
    ) -> Result<Option<u64>, sqlx::Error> {
        let query = sqlx::query::<DB>(statement).bind(user_id);
        let query = match text {
            Some(text) => query.bind(text.to_owned()),
            None => query,
        };
        let deleted = DB::rows_affected(&query.execute(&mut *connection).await?);
        let Some(left) = count_of_left(statement, DB::CONFIRMS_NONE, deleted) else {
            return Ok(Some(deleted));
        };
        let left = sqlx::AssertSqlSafe(left);
        let query = sqlx::query_as::<DB, (i64,)>(left).bind(user_id);
        let query = match text {
            Some(text) => query.bind(text.to_owned()),
            None => query,
        };
        let (left,) = query.fetch_one(connection).await?;
        Ok(deleted_none(left))
    }

    pub(crate) async fn delete_token(
        pool: &Pool<DB>,
        user_id: i32,
        token_hash: &str,
    ) -> Result<u64, SessionRegistryError> {
        Self::delete(pool, Self::SQL.delete_token, user_id, Some(token_hash)).await
    }

    pub(crate) async fn delete_reference(
        pool: &Pool<DB>,
        user_id: i32,
        public_id: &str,
    ) -> Result<u64, SessionRegistryError> {
        Self::delete(pool, Self::SQL.delete_reference, user_id, Some(public_id)).await
    }

    pub(crate) async fn delete_others(
        pool: &Pool<DB>,
        user_id: i32,
        keep_hash: &str,
    ) -> Result<u64, SessionRegistryError> {
        Self::delete(pool, Self::SQL.delete_others, user_id, Some(keep_hash)).await
    }

    pub(crate) async fn delete_user(
        pool: &Pool<DB>,
        user_id: i32,
    ) -> Result<u64, SessionRegistryError> {
        Self::delete(pool, Self::SQL.delete_user, user_id, None).await
    }

    pub(crate) async fn list(
        pool: &Pool<DB>,
        user_id: i32,
        now: i64,
        limit: u32,
    ) -> Result<Vec<StoredRow>, SessionRegistryError> {
        sqlx::query_as::<DB, StoredRow>(Self::SQL.list_user)
            .bind(user_id)
            .bind(now)
            .bind(i64::from(limit))
            .fetch_all(pool)
            .await
            .map_err(unavailable)
    }

    /// Deletes at most `limit` expired sessions in one transaction.
    pub(crate) async fn purge(
        pool: &Pool<DB>,
        now: i64,
        limit: u32,
    ) -> Result<u64, SessionRegistryError> {
        let mut transaction = super::begin::begin(pool, None, Some(Self::SQL.begin))
            .await
            .map_err(unavailable)?;
        let expired: Vec<(String,)> = sqlx::query_as::<DB, (String,)>(Self::SQL.expired)
            .bind(now)
            .bind(i64::from(limit))
            .fetch_all(&mut *transaction)
            .await
            .map_err(unavailable)?;
        let mut deleted = 0;
        for (token_hash,) in expired {
            let result = sqlx::query::<DB>(Self::SQL.delete_hash)
                .bind(token_hash)
                .execute(&mut *transaction)
                .await
                .map_err(unavailable)?;
            deleted += DB::rows_affected(&result);
        }
        transaction.commit().await.map_err(unavailable)?;
        Ok(deleted)
    }
}

/// Implements [`sealed::Backend`] for a database with [`Ops`].
macro_rules! backend {
    ($database:ty) => {
        impl $crate::auth::session_registry::sql::SessionDatabase for $database {}

        impl $crate::auth::session_registry::sql::sealed::Backend for $database {
            async fn prepare(
                pool: &sqlx::Pool<Self>,
            ) -> Result<(), $crate::auth::session_registry::SessionRegistryError> {
                $crate::auth::session_registry::sql::Ops::<Self>::prepare(pool).await
            }

            async fn prepare_with_accounts_table(
                pool: &sqlx::Pool<Self>,
                table: String,
                column: String,
            ) -> Result<(), $crate::auth::session_registry::SessionRegistryError> {
                $crate::auth::session_registry::sql::Ops::<Self>::prepare_with_accounts_table(
                    pool, table, column,
                )
                .await
            }

            async fn probe(
                pool: &sqlx::Pool<Self>,
            ) -> Result<(), $crate::auth::session_registry::SessionRegistryError> {
                $crate::auth::session_registry::sql::Ops::<Self>::probe(pool).await
            }

            async fn verify_accounts_table(
                pool: &sqlx::Pool<Self>,
                table: String,
                column: String,
            ) -> Result<(), $crate::auth::session_registry::SessionRegistryError> {
                $crate::auth::session_registry::sql::Ops::<Self>::verify_accounts_table(
                    pool, table, column,
                )
                .await
            }

            async fn delete_user_on(
                connection: &mut <Self as sqlx::Database>::Connection,
                user_id: i32,
            ) -> Result<u64, $crate::auth::session_registry::SessionRegistryError> {
                $crate::auth::session_registry::sql::Ops::<Self>::delete_user_on(
                    connection, user_id,
                )
                .await
            }

            async fn insert(
                pool: &sqlx::Pool<Self>,
                row: $crate::auth::session_registry::sql::NewRow,
                per_user: u32,
            ) -> Result<(), $crate::auth::session_registry::SessionRegistryError> {
                $crate::auth::session_registry::sql::Ops::<Self>::insert(pool, row, per_user).await
            }

            async fn find(
                pool: &sqlx::Pool<Self>,
                token_hash: &str,
            ) -> Result<
                Option<$crate::auth::session_registry::sql::StoredRow>,
                $crate::auth::session_registry::SessionRegistryError,
            > {
                $crate::auth::session_registry::sql::Ops::<Self>::find(pool, token_hash).await
            }

            async fn touch(
                pool: &sqlx::Pool<Self>,
                token_hash: &str,
                last_seen_at: i64,
            ) -> Result<(), $crate::auth::session_registry::SessionRegistryError> {
                $crate::auth::session_registry::sql::Ops::<Self>::touch(
                    pool,
                    token_hash,
                    last_seen_at,
                )
                .await
            }

            async fn delete_token(
                pool: &sqlx::Pool<Self>,
                user_id: i32,
                token_hash: &str,
            ) -> Result<u64, $crate::auth::session_registry::SessionRegistryError> {
                $crate::auth::session_registry::sql::Ops::<Self>::delete_token(
                    pool, user_id, token_hash,
                )
                .await
            }

            async fn delete_reference(
                pool: &sqlx::Pool<Self>,
                user_id: i32,
                public_id: &str,
            ) -> Result<u64, $crate::auth::session_registry::SessionRegistryError> {
                $crate::auth::session_registry::sql::Ops::<Self>::delete_reference(
                    pool, user_id, public_id,
                )
                .await
            }

            async fn delete_others(
                pool: &sqlx::Pool<Self>,
                user_id: i32,
                keep_hash: &str,
            ) -> Result<u64, $crate::auth::session_registry::SessionRegistryError> {
                $crate::auth::session_registry::sql::Ops::<Self>::delete_others(
                    pool, user_id, keep_hash,
                )
                .await
            }

            async fn delete_user(
                pool: &sqlx::Pool<Self>,
                user_id: i32,
            ) -> Result<u64, $crate::auth::session_registry::SessionRegistryError> {
                $crate::auth::session_registry::sql::Ops::<Self>::delete_user(pool, user_id).await
            }

            async fn list(
                pool: &sqlx::Pool<Self>,
                user_id: i32,
                now: i64,
                limit: u32,
            ) -> Result<
                Vec<$crate::auth::session_registry::sql::StoredRow>,
                $crate::auth::session_registry::SessionRegistryError,
            > {
                $crate::auth::session_registry::sql::Ops::<Self>::list(pool, user_id, now, limit)
                    .await
            }

            async fn purge(
                pool: &sqlx::Pool<Self>,
                now: i64,
                limit: u32,
            ) -> Result<u64, $crate::auth::session_registry::SessionRegistryError> {
                $crate::auth::session_registry::sql::Ops::<Self>::purge(pool, now, limit).await
            }
        }
    };
}
pub(crate) use backend;

#[cfg(test)]
mod tests {
    use super::{count_of_left, deleted_none};

    #[test]
    fn only_a_delete_of_no_rows_is_looked_after() {
        let delete = "DELETE FROM sessions WHERE user_id = ?";
        assert_eq!(
            count_of_left(delete, true, 0).as_deref(),
            Some("SELECT COUNT(*) FROM sessions WHERE user_id = ? FOR UPDATE")
        );
        assert_eq!(count_of_left(delete, true, 1), None);
        assert_eq!(count_of_left(delete, false, 0), None);
        assert_eq!(count_of_left("UPDATE sessions", true, 0), None);
    }

    #[test]
    fn sessions_left_by_a_delete_of_no_rows_are_not_zero_deleted() {
        assert_eq!(deleted_none(0), Some(0));
        assert_eq!(deleted_none(2), None);
    }
}
