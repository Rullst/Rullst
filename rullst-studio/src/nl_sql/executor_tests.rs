#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::executor::{
    Engine, ExecuteError, QUERY_TIMEOUT, RowSink, at_deadline, finish, in_time, mysql_time_limit,
};
use axum::http::StatusCode;
use std::time::{Duration, Instant};

const POSTGRES: Engine = Engine::Server {
    begin: "BEGIN READ ONLY",
    settings: &["SET LOCAL statement_timeout = 5000"],
    bounded: true,
    version_time_limit: false,
};
const MYSQL: Engine = Engine::Server {
    begin: "START TRANSACTION READ ONLY",
    settings: &["SET SESSION sql_select_limit = 201"],
    bounded: false,
    version_time_limit: true,
};

#[test]
fn each_server_opens_its_transaction_read_only_in_one_statement() {
    assert_eq!(Engine::for_driver("postgres"), POSTGRES);
    // `mysql` also names MariaDB. Both refuse `SET TRANSACTION READ ONLY`
    // after `BEGIN`, so the transaction has to start read-only.
    assert_eq!(Engine::for_driver("mysql"), MYSQL);
    assert_eq!(Engine::for_driver("sqlite"), Engine::Sqlite);
    assert_eq!(Engine::for_driver(""), Engine::Sqlite);
    assert_eq!(QUERY_TIMEOUT, Duration::from_secs(5));
}

#[test]
fn mysql_and_mariadb_stop_the_statement_at_the_deadline_themselves() {
    let left = Duration::from_millis(4_321);
    assert_eq!(
        mysql_time_limit("8.0.40", left),
        "SET SESSION max_execution_time = 4321"
    );
    assert_eq!(
        mysql_time_limit("11.4.2-MariaDB-ubu2404", left),
        "SET SESSION max_statement_time = 4.321"
    );
    assert_eq!(
        mysql_time_limit("10.6.18-mariadb-log", Duration::from_millis(5_007)),
        "SET SESSION max_statement_time = 5.007"
    );
    // A part of a millisecond rounds up, so the server's limit never expires
    // before Studio's deadline.
    assert_eq!(
        mysql_time_limit("8.0.40", Duration::from_micros(4_320_001)),
        "SET SESSION max_execution_time = 4321"
    );
    assert_eq!(
        mysql_time_limit("11.4.2-MariaDB-ubu2404", Duration::from_micros(4_320_999)),
        "SET SESSION max_statement_time = 4.321"
    );
    // No time left still sets a limit: zero would mean none on both servers.
    assert_eq!(
        mysql_time_limit("8.4.0", Duration::ZERO),
        "SET SESSION max_execution_time = 1"
    );
    assert_eq!(
        mysql_time_limit("10.11.8-MariaDB", Duration::ZERO),
        "SET SESSION max_statement_time = 0.001"
    );
}

#[test]
fn a_semicolon_never_reaches_a_database() {
    for engine in [Engine::Sqlite, POSTGRES, MYSQL] {
        for text in [
            "SELECT 1; DELETE FROM items",
            "SELECT 1 AS [\"]; COMMIT; DELETE FROM items; SELECT 1 AS [\"]",
            "SELECT ';'",
            ";",
        ] {
            assert!(
                matches!(
                    engine.statement(text),
                    Err(ExecuteError::MultipleStatements)
                ),
                "{engine:?} {text}"
            );
        }
    }
}

#[test]
fn sqlite_and_postgres_parse_the_statement_inside_a_row_limited_select() {
    let bounded =
        "SELECT * FROM (SELECT id FROM items ORDER BY id) AS rullst_studio_rows LIMIT 201";
    assert_eq!(
        Engine::Sqlite
            .statement("SELECT id FROM items ORDER BY id")
            .unwrap(),
        bounded
    );
    assert_eq!(
        POSTGRES
            .statement("SELECT id FROM items ORDER BY id")
            .unwrap(),
        bounded
    );
    // MySQL and MariaDB refuse duplicate column names in a derived table.
    assert_eq!(
        MYSQL.statement("SELECT a.id, b.id FROM a JOIN b").unwrap(),
        "SELECT a.id, b.id FROM a JOIN b"
    );
}

#[test]
fn a_failed_rollback_is_an_error_whatever_the_statement_did() {
    let rows = || RowSink {
        columns: vec!["n".to_string()],
        rows: vec![vec!["1".to_string()]],
        truncated: false,
    };
    assert!(matches!(
        finish(Ok(rows()), Err(sqlx::Error::PoolClosed)),
        Err(ExecuteError::RollbackFailed)
    ));
    assert!(matches!(
        finish(Err(sqlx::Error::RowNotFound), Err(sqlx::Error::PoolClosed)),
        Err(ExecuteError::RollbackFailed)
    ));
    assert!(matches!(
        finish(Err(sqlx::Error::RowNotFound), Ok(())),
        Err(ExecuteError::Database)
    ));
    let kept = finish(Ok(rows()), Ok(())).unwrap();
    assert_eq!(kept.columns, ["n"]);
    assert_eq!(kept.rows, [["1"]]);
    assert!(!kept.truncated);
}

#[test]
fn a_database_failure_at_or_after_the_deadline_is_a_timeout() {
    let deadline = Instant::now();
    let before = deadline - Duration::from_millis(1);
    let after = deadline + Duration::from_millis(1);
    let refused = || ExecuteError::Database;

    assert!(matches!(
        at_deadline(refused(), before, deadline),
        ExecuteError::Database
    ));
    assert!(matches!(
        at_deadline(refused(), deadline, deadline),
        ExecuteError::Timeout
    ));
    assert!(matches!(
        at_deadline(refused(), after, deadline),
        ExecuteError::Timeout
    ));
    // Only a database failure can be the deadline's doing.
    assert!(matches!(
        at_deadline(ExecuteError::RollbackFailed, after, deadline),
        ExecuteError::RollbackFailed
    ));
    assert!(matches!(
        at_deadline(ExecuteError::MultipleStatements, after, deadline),
        ExecuteError::MultipleStatements
    ));
    assert!(matches!(
        at_deadline(ExecuteError::Unsupported("why"), after, deadline),
        ExecuteError::Unsupported("why")
    ));
}

#[test]
fn every_failure_has_its_status_and_text() {
    assert_eq!(
        ExecuteError::Unavailable.response(),
        (
            StatusCode::SERVICE_UNAVAILABLE,
            "Database pool is not initialized."
        )
    );
    assert_eq!(
        ExecuteError::MultipleStatements.response(),
        (
            StatusCode::BAD_REQUEST,
            "Only a single read-only SELECT statement is permitted."
        )
    );
    assert_eq!(
        ExecuteError::Unsupported("why").response(),
        (StatusCode::NOT_IMPLEMENTED, "why")
    );
    assert_eq!(
        ExecuteError::Database.response(),
        (
            StatusCode::BAD_REQUEST,
            "Database rejected the read-only query; verify table and column names."
        )
    );
    assert_eq!(
        ExecuteError::Timeout.response(),
        (
            StatusCode::GATEWAY_TIMEOUT,
            "Read-only query exceeded the 5-second execution limit."
        )
    );
    assert_eq!(
        ExecuteError::RollbackFailed.response(),
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Studio could not roll back the read-only transaction and closed its connection. \
             Check the database before relying on its state."
        )
    );
}

#[test]
fn rows_that_arrive_at_or_after_the_deadline_are_a_timeout() {
    let deadline = Instant::now();
    let before = deadline - Duration::from_millis(1);
    let after = deadline + Duration::from_millis(1);
    // What MySQL answers when its own limit interrupts `SLEEP()`.
    let sink = || RowSink {
        columns: vec!["rullst_slept".to_string()],
        rows: vec![vec!["1".to_string()]],
        truncated: false,
    };

    let kept = in_time(sink(), before, deadline).unwrap();
    assert_eq!(kept.rows, [["1"]]);
    assert!(matches!(
        in_time(sink(), deadline, deadline),
        Err(ExecuteError::Timeout)
    ));
    assert!(matches!(
        in_time(sink(), after, deadline),
        Err(ExecuteError::Timeout)
    ));
}
