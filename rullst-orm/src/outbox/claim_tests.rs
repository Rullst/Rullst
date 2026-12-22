use super::claim::{
    Clock, DEADLOCK_RETRIES, retries_deadlock, retry_deadlocks, retry_pause, sqlstate,
};
use crate::Error;
use std::borrow::Cow;
use std::time::Duration;

/// A database error with a fixed SQLSTATE.
#[derive(Debug)]
struct Coded(&'static str);

impl std::fmt::Display for Coded {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "error {}", self.0)
    }
}

impl std::error::Error for Coded {}

impl sqlx::error::DatabaseError for Coded {
    fn message(&self) -> &str {
        "coded"
    }
    fn code(&self) -> Option<Cow<'_, str>> {
        Some(Cow::Borrowed(self.0))
    }
    fn as_error(&self) -> &(dyn std::error::Error + Send + Sync + 'static) {
        self
    }
    fn as_error_mut(&mut self) -> &mut (dyn std::error::Error + Send + Sync + 'static) {
        self
    }
    fn into_error(self: Box<Self>) -> Box<dyn std::error::Error + Send + Sync + 'static> {
        self
    }
    fn kind(&self) -> sqlx::error::ErrorKind {
        sqlx::error::ErrorKind::Other
    }
}

fn coded(code: &'static str) -> sqlx::Error {
    sqlx::Error::Database(Box::new(Coded(code)))
}

/// Runs `retry_deadlocks` on an attempt that fails with `errors` in turn
/// and then succeeds; returns the result and the number of attempts.
async fn run(driver: &str, errors: Vec<sqlx::Error>) -> (Result<u8, Error>, usize) {
    let mut errors = errors.into_iter();
    let mut attempts = 0;
    let result = retry_deadlocks(driver, || {
        attempts += 1;
        let next = errors.next().map_or(Ok(7), Err);
        async move { Ok(next) }
    })
    .await;
    (result, attempts)
}

#[test]
fn a_claims_clock_goes_on_unless_it_is_fixed() {
    let clock = |fixed| Clock { started: 7, fixed };
    assert_eq!(clock(true).now(), 7);
    assert!(clock(false).now() > 1_700_000_000);
}

#[test]
fn the_sqlstate_of_a_database_error_is_read() {
    assert_eq!(sqlstate(&coded("40001")).as_deref(), Some("40001"));
    assert_eq!(sqlstate(&sqlx::Error::RowNotFound), None);
}

#[tokio::test]
async fn a_deadlock_is_retried_three_times_then_returned() {
    let (result, attempts) = run("mysql", vec![coded("40001"), coded("40001")]).await;
    assert_eq!(result.unwrap(), 7);
    assert_eq!(attempts, 3);

    let (result, attempts) = run("mysql", (0..4).map(|_| coded("40001")).collect()).await;
    assert!(matches!(result, Err(Error::DatabaseError(_))));
    assert_eq!(attempts, 4);
}

#[tokio::test]
async fn other_errors_are_returned_at_once() {
    let (result, attempts) = run("mysql", vec![coded("HY000")]).await;
    assert!(matches!(result, Err(Error::DatabaseError(_))));
    assert_eq!(attempts, 1);
    let (result, attempts) = run("postgres", vec![coded("40001")]).await;
    assert!(result.is_err());
    assert_eq!(attempts, 1);
    let (result, attempts) = run("mysql", vec![sqlx::Error::RowNotFound]).await;
    assert!(matches!(result, Err(Error::RecordNotFound)));
    assert_eq!(attempts, 1);

    let mut attempts = 0;
    let result: Result<u8, Error> = retry_deadlocks("mysql", || {
        attempts += 1;
        async { Err(Error::Validation("outer".to_string())) }
    })
    .await;
    assert!(matches!(result, Err(Error::Validation(_))));
    assert_eq!(attempts, 1);
}

#[test]
fn only_a_mysql_deadlock_is_retried_and_only_three_times() {
    assert_eq!(DEADLOCK_RETRIES, 3);
    for retries in 0..DEADLOCK_RETRIES {
        assert!(retries_deadlock("mysql", Some("40001"), retries));
    }
    assert!(!retries_deadlock("mysql", Some("40001"), DEADLOCK_RETRIES));
    // A lock wait timeout (1205, HY000) or another error is returned.
    assert!(!retries_deadlock("mysql", Some("HY000"), 0));
    assert!(!retries_deadlock("mysql", None, 0));
    // PostgreSQL and SQLite never retry.
    assert!(!retries_deadlock("postgres", Some("40001"), 0));
    assert!(!retries_deadlock("sqlite", Some("40001"), 0));
}

#[test]
fn retry_pauses_spread_and_double() {
    assert_eq!(retry_pause(0, 0), Duration::from_millis(5));
    assert_eq!(retry_pause(45, 0), Duration::from_millis(50));
    assert_eq!(retry_pause(46, 0), Duration::from_millis(5));
    assert_eq!(retry_pause(255, 0), Duration::from_millis(5 + 255 % 46));
    assert_eq!(retry_pause(0, 1), Duration::from_millis(10));
    assert_eq!(retry_pause(45, 1), Duration::from_millis(100));
    assert_eq!(retry_pause(0, 2), Duration::from_millis(20));
    assert_eq!(retry_pause(45, 2), Duration::from_millis(200));
    assert_eq!(retry_pause(45, 3), Duration::from_millis(200));
    assert_eq!(retry_pause(45, u32::MAX), Duration::from_millis(200));
    assert!((0..=u8::MAX).all(|random| {
        let pause = retry_pause(random, 0);
        pause >= Duration::from_millis(5) && pause <= Duration::from_millis(50)
    }));
}
