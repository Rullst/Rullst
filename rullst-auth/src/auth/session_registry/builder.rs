//! [`SessionRegistryBuilder`]: `rullst_auth_sessions` with a cascading
//! foreign key on `user_id`.

use super::registry::bounded;
use super::{SessionDatabase, SessionRegistry, SessionRegistryError};
use sqlx::Pool;
use std::fmt;
use std::marker::PhantomData;

/// Builder returned by [`SessionRegistry::with_accounts_table`] to create or
/// open `rullst_auth_sessions` with a cascading foreign key on `user_id`.
pub struct SessionRegistryBuilder<DB: SessionDatabase> {
    table: String,
    column: String,
    _database: PhantomData<fn() -> DB>,
}

impl<DB: SessionDatabase> SessionRegistryBuilder<DB> {
    pub(super) fn new(table: String, column: String) -> Self {
        Self {
            table,
            column,
            _database: PhantomData,
        }
    }

    /// Creates `rullst_auth_sessions` with `REFERENCES <table>(<column>) ON
    /// DELETE CASCADE` and its indexes when missing; existing ones are kept,
    /// and an existing table must already have that key.
    ///
    /// # Errors
    /// [`SessionRegistryError::InvalidInput`] if `table` or `column` is not a
    /// valid identifier (`[A-Za-z_][A-Za-z0-9_]{0,62}`),
    /// [`SessionRegistryError::PermissionDenied`] if the role may not create
    /// the table or its indexes (needed even when they exist; see
    /// [`connect`](Self::connect)),
    /// [`SessionRegistryError::Unavailable`] if schema creation fails
    /// otherwise, or
    /// [`SessionRegistryError::MissingForeignKey`] if the table exists
    /// without the key (nothing is changed).
    pub async fn create_table(self, pool: &Pool<DB>) -> Result<(), SessionRegistryError> {
        let table = self.table;
        let column = self.column;
        bounded(DB::prepare_with_accounts_table(pool, table, column)).await
    }

    /// Creates the table with the cascading foreign key when missing and
    /// returns the connected [`SessionRegistry`]. Fails as
    /// [`create_table`](Self::create_table) does, including with
    /// [`MissingForeignKey`](SessionRegistryError::MissingForeignKey) for a
    /// table that exists without the key.
    pub async fn open(self, pool: Pool<DB>) -> Result<SessionRegistry<DB>, SessionRegistryError> {
        bounded(DB::prepare_with_accounts_table(
            &pool,
            self.table,
            self.column,
        ))
        .await?;
        SessionRegistry::connect(pool).await
    }

    /// The registry over `pool` after checking, without any DDL, that
    /// `rullst_auth_sessions` exists and has the cascading foreign key: the
    /// path for a role that may only read and write rows (`SELECT`,
    /// `INSERT`, `UPDATE` and `DELETE` on the table, and the right to read
    /// the catalog, which every role has), while the migrations that create
    /// the table run as its owner.
    ///
    /// # Errors
    /// [`InvalidInput`](SessionRegistryError::InvalidInput) for an invalid
    /// identifier, [`MissingForeignKey`](SessionRegistryError::MissingForeignKey)
    /// for a table without the key,
    /// [`PermissionDenied`](SessionRegistryError::PermissionDenied) when the
    /// role may not read the table, and
    /// [`Unavailable`](SessionRegistryError::Unavailable) when the table is
    /// missing or the database does not answer.
    ///
    /// Added in 13.1.0.
    pub async fn connect(
        self,
        pool: Pool<DB>,
    ) -> Result<SessionRegistry<DB>, SessionRegistryError> {
        bounded(DB::verify_accounts_table(&pool, self.table, self.column)).await?;
        Ok(SessionRegistry::from_checked_pool(pool))
    }
}

impl<DB: SessionDatabase> Clone for SessionRegistryBuilder<DB> {
    fn clone(&self) -> Self {
        Self {
            table: self.table.clone(),
            column: self.column.clone(),
            _database: PhantomData,
        }
    }
}

impl<DB: SessionDatabase> fmt::Debug for SessionRegistryBuilder<DB> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SessionRegistryBuilder")
            .field("table", &self.table)
            .field("column", &self.column)
            .finish()
    }
}
