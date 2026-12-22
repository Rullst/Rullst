use std::borrow::Cow;
use std::fmt;

use super::{
    APPLICATION, Cause, ENDED, HEALTH, Health, OPEN, Probe, SUSPECT, ended_by_application,
    mysql_number, refuse, state_after,
};
use crate::Error;

#[derive(Debug)]
struct Fake {
    text: &'static str,
    code: Option<&'static str>,
    constraint: Option<&'static str>,
}

impl fmt::Display for Fake {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.text)
    }
}

impl std::error::Error for Fake {}

impl sqlx::error::DatabaseError for Fake {
    fn message(&self) -> &str {
        self.text
    }
    fn code(&self) -> Option<Cow<'_, str>> {
        self.code.map(Cow::Borrowed)
    }
    fn constraint(&self) -> Option<&str> {
        self.constraint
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

#[test]
fn only_errors_that_can_end_a_transaction_change_its_state() {
    for managed in [false, true] {
        for driver in ["postgres", "sqlite"] {
            assert_eq!(
                state_after(driver, None, Some("23505"), managed, false),
                SUSPECT
            );
            assert_eq!(state_after(driver, None, None, managed, false), SUSPECT);
        }
        let mysql = |number, code| state_after("mysql", Some(number), Some(code), managed, false);
        assert_eq!(mysql(1205, "HY000"), SUSPECT);
        assert_eq!(mysql(1020, "HY000"), SUSPECT);
        assert_eq!(mysql(1062, "23000"), OPEN);
        // A trigger's `SIGNAL SQLSTATE '40001'`: the transaction goes on.
        assert_eq!(mysql(1644, "40001"), SUSPECT);
        assert_eq!(state_after("mysql", None, None, managed, false), OPEN);
    }
    assert_eq!(
        state_after("mysql", Some(1213), Some("40001"), true, false),
        ENDED
    );
    // A deadlock of another connection only asks for a probe.
    assert_eq!(
        state_after("mysql", Some(1213), Some("40001"), false, false),
        SUSPECT
    );
}

#[test]
fn a_mysql_migration_may_ignore_all_but_a_lost_transaction() {
    let mysql =
        |number, code, managed| state_after("mysql", Some(number), Some(code), managed, true);
    for managed in [false, true] {
        assert_eq!(mysql(1364, "HY000", managed), OPEN);
        assert_eq!(mysql(1205, "HY000", managed), OPEN);
        assert_eq!(mysql(1644, "40001", managed), OPEN);
        assert_eq!(mysql(1020, "HY000", managed), SUSPECT);
        // The other databases roll their DDL back.
        assert_eq!(
            state_after("postgres", None, Some("42P07"), managed, true),
            SUSPECT
        );
        assert_eq!(state_after("sqlite", None, None, managed, true), SUSPECT);
    }
    assert_eq!(mysql(1213, "40001", true), ENDED);
    assert_eq!(mysql(1213, "40001", false), SUSPECT);
}

#[test]
fn the_mysql_error_number_starts_its_text() {
    assert_eq!(mysql_number("1213 (40001): Deadlock found"), Some(1213));
    assert_eq!(mysql_number("2006: gone away"), Some(2006));
    assert_eq!(mysql_number("(code: 19) UNIQUE"), None);
    assert_eq!(mysql_number("99999999 (x)"), None);
    assert_eq!(mysql_number(""), None);
}

#[test]
fn only_a_mysql_migration_may_end_its_transaction() {
    assert!(!super::may_end_unnoticed("mysql", true));
    assert!(super::may_end_unnoticed("mysql", false));
    for driver in ["postgres", "sqlite"] {
        assert!(super::may_end_unnoticed(driver, true));
        assert!(super::may_end_unnoticed(driver, false));
    }
}

#[test]
fn each_database_has_its_own_probe() {
    assert_eq!(Probe::for_driver("mysql"), Probe::Savepoint);
    assert_eq!(Probe::for_driver("postgres"), Probe::Select);
    assert_eq!(Probe::for_driver("sqlite"), Probe::Begin);
}

#[test]
fn an_ended_transaction_stays_ended_and_keeps_its_cause() {
    let health = Health::default();
    assert_eq!(health.state(), OPEN);
    health.raise(SUSPECT, Some(Cause::Statement("first".into())));
    health.raise(OPEN, None);
    assert_eq!(health.state(), SUSPECT);
    health.raise(ENDED, Some(Cause::Refused("COMMIT")));
    health.raise(SUSPECT, Some(Cause::Statement("later".into())));
    assert_eq!(health.state(), ENDED);
    assert_eq!(health.cause(), Cause::Refused("COMMIT"));
}

#[test]
fn the_postgres_error_says_what_to_do_instead_of_a_retry() {
    let health = Health::default();
    health.note(
        "postgres",
        &Fake {
            text: "duplicate key value (secret)",
            code: Some("23505"),
            constraint: Some("users_email_key"),
        },
        true,
    );
    let aborted = Fake {
        text: "current transaction is aborted",
        code: Some("25P02"),
        constraint: None,
    };
    health.note("postgres", &aborted, true);
    assert_eq!(health.state(), SUSPECT);
    health.raise(ENDED, None);

    // 13.0's result, unless the application opted in.
    assert!(health.outcome("postgres", false).is_ok());
    let Err(Error::DatabaseError(message)) = health.outcome("postgres", true) else {
        panic!("the transaction ended");
    };
    assert!(message.contains("constraint `users_email_key` violated"));
    assert!(message.contains("nested Orm::transaction") && message.contains("ON CONFLICT"));
    assert!(!message.contains("again") && !message.contains("secret"));
    // The other databases stored half of the work, so nothing opts out.
    for driver in ["mysql", "sqlite"] {
        assert!(matches!(
            health.outcome(driver, false),
            Err(Error::DatabaseError(message)) if message.contains("run the whole Orm::transaction again")
        ));
    }
}

#[test]
fn errors_without_a_constraint_are_named_by_their_code() {
    let mut error = Fake {
        text: "x",
        code: Some("42P01"),
        constraint: None,
    };
    assert_eq!(super::describe(&error), "SQLSTATE 42P01");
    error.code = None;
    assert_eq!(super::describe(&error), "a database error");
}

#[tokio::test]
async fn a_refused_statement_fails_the_commit_and_an_applied_one_ends_the_checks() {
    let health = Health::default();
    health.scope(async { refuse("ROLLBACK") }).await;
    assert_eq!(health.state(), ENDED);
    for driver in ["postgres", "mysql", "sqlite"] {
        assert!(matches!(
            health.outcome(driver, true),
            Err(Error::Validation(message)) if message.contains("refused ROLLBACK")
        ));
    }
    let health = Health::default();
    health.scope(async { ended_by_application("COMMIT") }).await;
    health.raise(ENDED, None);
    assert_eq!(health.state(), APPLICATION);
    assert!(health.outcome("mysql", true).is_ok());
}

#[tokio::test]
async fn the_test_sandbox_is_watched() {
    assert!(HEALTH.try_with(|_| ()).is_err());
    assert!(super::watch(async { HEALTH.try_with(|_| ()).is_ok() }).await);
}
