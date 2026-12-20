//! The secret-free class of a SQLx error that became
//! [`SessionRegistryError::Unavailable`](super::SessionRegistryError::Unavailable),
//! logged so an operator can see why the registry failed.
//!
//! It keeps the error's kind, the database's error code as SQLx reports it
//! (the SQLSTATE of PostgreSQL, such as `25P02`, and of MySQL, such as
//! `23000`, not the MySQL error number; a SQLite extended result code) and an
//! I/O error kind: never a message, SQL text, bound value or connection
//! setting, which can carry personal data or credentials.

/// What [`super::sql::unavailable`] logs of a SQLx error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StorageCause {
    /// The SQLx error variant, in snake case.
    pub(crate) kind: &'static str,
    /// The database's error code, for a database error that has one.
    pub(crate) code: Option<String>,
    /// The operating-system error kind, for an I/O error.
    pub(crate) io: Option<std::io::ErrorKind>,
}

impl StorageCause {
    pub(crate) fn of(error: &sqlx::Error) -> Self {
        let kind = match error {
            sqlx::Error::Database(_) => "database",
            sqlx::Error::Io(_) => "io",
            sqlx::Error::PoolTimedOut => "pool_timed_out",
            sqlx::Error::PoolClosed => "pool_closed",
            sqlx::Error::Tls(_) => "tls",
            sqlx::Error::Protocol(_) => "protocol",
            sqlx::Error::Configuration(_) => "configuration",
            sqlx::Error::WorkerCrashed => "worker_crashed",
            sqlx::Error::RowNotFound => "row_not_found",
            sqlx::Error::ColumnDecode { .. } | sqlx::Error::Decode(_) => "decode",
            _ => "other",
        };
        let code = match error {
            sqlx::Error::Database(error) => error.code().map(|code| code.into_owned()),
            _ => None,
        };
        let io = match error {
            sqlx::Error::Io(error) => Some(error.kind()),
            _ => None,
        };
        Self { kind, code, io }
    }
}

#[cfg(all(test, feature = "session-registry-sqlite"))]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::StorageCause;
    use sqlx::{Connection, SqliteConnection};

    #[test]
    fn non_database_errors_keep_only_their_kind() {
        let cases = [
            (sqlx::Error::PoolTimedOut, "pool_timed_out"),
            (sqlx::Error::PoolClosed, "pool_closed"),
            (sqlx::Error::WorkerCrashed, "worker_crashed"),
            (sqlx::Error::RowNotFound, "row_not_found"),
            (sqlx::Error::Protocol("secret detail".into()), "protocol"),
            (
                sqlx::Error::Configuration("secret detail".into()),
                "configuration",
            ),
            (sqlx::Error::Tls("secret detail".into()), "tls"),
            (sqlx::Error::Decode("secret detail".into()), "decode"),
            (
                sqlx::Error::ColumnDecode {
                    index: "secret".into(),
                    source: "secret detail".into(),
                },
                "decode",
            ),
            (sqlx::Error::BeginFailed, "other"),
        ];
        for (error, kind) in cases {
            let cause = StorageCause::of(&error);
            assert_eq!(cause.kind, kind, "{error:?}");
            assert_eq!(cause.code, None);
            assert_eq!(cause.io, None);
            assert!(!format!("{cause:?}").contains("secret"));
        }
        let io = sqlx::Error::Io(std::io::Error::new(
            std::io::ErrorKind::ConnectionReset,
            "secret detail",
        ));
        let cause = StorageCause::of(&io);
        assert_eq!(cause.kind, "io");
        assert_eq!(cause.io, Some(std::io::ErrorKind::ConnectionReset));
        assert!(!format!("{cause:?}").contains("secret"));
    }

    #[tokio::test]
    async fn database_errors_keep_their_code_but_no_message() {
        let mut connection = SqliteConnection::connect("sqlite::memory:").await.unwrap();
        sqlx::query("CREATE TABLE t (v TEXT UNIQUE)")
            .execute(&mut connection)
            .await
            .unwrap();
        let duplicate =
            sqlx::query("INSERT INTO t VALUES ('person@example.com'), ('person@example.com')")
                .execute(&mut connection)
                .await
                .unwrap_err();
        let cause = StorageCause::of(&duplicate);
        assert_eq!(cause.kind, "database");
        // SQLITE_CONSTRAINT_UNIQUE, an extended result code.
        assert_eq!(cause.code.as_deref(), Some("2067"));
        assert_eq!(cause.io, None);
        assert!(!format!("{cause:?}").contains("example.com"));
    }
}
