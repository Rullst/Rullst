//! The cascading-key check of
//! [`with_accounts_table`](super::SessionRegistry::with_accounts_table),
//! read from the database's catalog, and its read-only path for a role that
//! may not run DDL.

use super::SessionRegistryError;
use super::sql::{Dialect, Ops, unavailable, validate_sql_identifier};
use sqlx::{ColumnIndex, Database, Decode, Encode, Executor, IntoArguments, Pool, Type};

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
    /// Fails with [`SessionRegistryError::MissingForeignKey`] unless the
    /// catalog lists a foreign key from `rullst_auth_sessions.user_id` to
    /// `table`.`column` with `ON DELETE CASCADE`.
    pub(crate) async fn check_accounts_key(
        connection: &mut <DB as Database>::Connection,
        table: &str,
        column: &str,
    ) -> Result<(), SessionRegistryError> {
        let (keys,): (i64,) = sqlx::query_as::<DB, (i64,)>(DB::ACCOUNTS_KEY)
            .bind(table.to_owned())
            .bind(column.to_owned())
            .fetch_one(&mut *connection)
            .await
            .map_err(DB::refused)?;
        if keys == 0 {
            return Err(SessionRegistryError::MissingForeignKey);
        }
        Ok(())
    }

    /// Checks, without any DDL, that `rullst_auth_sessions` exists and is
    /// readable and that it has the cascading key to `table`.`column`.
    pub(crate) async fn verify_accounts_table(
        pool: &Pool<DB>,
        table: String,
        column: String,
    ) -> Result<(), SessionRegistryError> {
        validate_sql_identifier(&table, "accounts table")?;
        validate_sql_identifier(&column, "accounts column")?;
        let mut connection = pool.acquire().await.map_err(unavailable)?;
        sqlx::query_as::<DB, (i64,)>(DB::STATEMENTS.probe)
            .fetch_one(&mut *connection)
            .await
            .map_err(DB::refused)?;
        Self::check_accounts_key(&mut connection, &table, &column).await
    }
}
