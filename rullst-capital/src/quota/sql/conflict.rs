//! Repeats a MySQL/MariaDB transaction that the server refused because of a
//! concurrent one, as `rullst-connect`'s `SqlChallengeStore` does.
//!
//! Only transactions that the store opens itself are repeated: a caller's own
//! transaction holds statements the store does not know. The webhook replay
//! store needs none of this: its transactions first lock one configuration
//! row, before any read that opens a snapshot, so they run one at a time.

use rullst_orm::sqlx::{self, Any, Transaction};

/// How often a transaction runs before a conflict is the caller's error.
const ATTEMPTS: u32 = 10;

/// How an attempt after a conflict begins. The first one uses the server's
/// default, normally `REPEATABLE READ`, where MariaDB refuses rows newer than
/// the transaction's first read; without that, repeated transactions wait for
/// each other's row locks instead. The store decides with conditional updates
/// and unique keys, never with an earlier read, so both levels are exact.
const BEGIN_AGAIN: &str =
    "SET TRANSACTION ISOLATION LEVEL READ COMMITTED; START TRANSACTION READ WRITE";

/// The errors that ask to repeat the transaction: `ER_LOCK_DEADLOCK`, where
/// InnoDB already rolled it back, and MariaDB's `ER_CHECKREAD` for a row
/// changed since the transaction's snapshot.
const CONFLICTS: [u16; 2] = [1213, 1020];

/// `ER_BINLOG_STMT_MODE_AND_ROW_ENGINE`: with `binlog_format=STATEMENT` the
/// server refuses to change rows at `READ COMMITTED`.
const NEEDS_DEFAULT_ISOLATION: u16 = 1665;

/// Why one attempt failed.
#[derive(Debug)]
pub(super) enum Failure<E> {
    Conflict(E),
    /// The server does not log changes made at the attempt's isolation level.
    Isolation(E),
    Other(E),
}

impl<E> Failure<E> {
    /// Maps the failure of a statement inside the transaction to `error`;
    /// `mysql` is true on MySQL and MariaDB, the only servers repeated here.
    pub(super) fn during(mysql: bool, error: E) -> impl FnOnce(sqlx::Error) -> Self {
        move |cause| {
            let number = cause
                .as_database_error()
                .filter(|_| mysql)
                .and_then(|cause| server_number(&cause.to_string()));
            Self::classify(number, error)
        }
    }

    fn classify(number: Option<u16>, error: E) -> Self {
        match number {
            Some(number) if CONFLICTS.contains(&number) => Self::Conflict(error),
            Some(NEEDS_DEFAULT_ISOLATION) => Self::Isolation(error),
            _ => Self::Other(error),
        }
    }

    pub(super) fn into_error(self) -> E {
        match self {
            Self::Conflict(error) | Self::Isolation(error) | Self::Other(error) => error,
        }
    }
}

impl<E> From<E> for Failure<E> {
    fn from(error: E) -> Self {
        Self::Other(error)
    }
}

/// The number that starts the text of SQLx's MySQL errors, such as
/// `1213 (40001): Deadlock found`. The SQLSTATE says less: 1020 has the
/// general `HY000`.
fn server_number(text: &str) -> Option<u16> {
    let end = text.find(|character: char| !character.is_ascii_digit())?;
    text.get(..end)?.parse().ok()
}

/// Runs a transaction until it commits or fails for another reason than a
/// conflict, at most [`ATTEMPTS`] times. `attempt` receives the statement to
/// begin with, or `None` for the driver's own. An attempt that met a conflict
/// was rolled back by [`finish`] before the next one begins, so nothing is
/// done twice; one whose commit or rollback failed is never repeated. A
/// server that refuses [`BEGIN_AGAIN`]'s isolation level gets the remaining
/// attempts at its own.
pub(super) async fn repeat_conflicts<T, E, F>(
    mut attempt: impl FnMut(Option<&'static str>) -> F,
) -> Result<T, E>
where
    F: Future<Output = Result<T, Failure<E>>>,
{
    let mut attempts = 1;
    let mut begin_statement = None;
    let mut begin_again = Some(BEGIN_AGAIN);
    loop {
        match attempt(begin_statement).await {
            Ok(value) => return Ok(value),
            Err(Failure::Conflict(_)) if attempts < ATTEMPTS => {
                begin_statement = begin_again;
            }
            Err(Failure::Isolation(_)) if attempts < ATTEMPTS && begin_statement.is_some() => {
                begin_again = None;
                begin_statement = None;
            }
            Err(failure) => return Err(failure.into_error()),
        }
        attempts += 1;
    }
}

/// Commits after a success and rolls back after a failure. When either fails,
/// what the server kept is unknown and `unavailable` is returned, which
/// [`repeat_conflicts`] does not repeat.
pub(super) async fn finish<T, E>(
    transaction: Transaction<'static, Any>,
    result: Result<T, Failure<E>>,
    unavailable: E,
) -> Result<T, Failure<E>> {
    let ended = if result.is_ok() {
        transaction.commit().await
    } else {
        transaction.rollback().await
    };
    match ended {
        Ok(()) => result,
        Err(_) => Err(Failure::Other(unavailable)),
    }
}

#[cfg(test)]
#[path = "conflict_tests.rs"]
mod tests;
