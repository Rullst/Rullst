//! Detects a managed transaction that ended before its closure returned.
//!
//! A server can roll back a whole transaction because one statement failed:
//! MySQL/MariaDB do for a deadlock victim, and SQLite does for
//! `ON CONFLICT ROLLBACK`, a full disk or an I/O error. The connection is then
//! outside a transaction, so each later statement would commit on its own.
//! PostgreSQL instead refuses every later statement and answers the final
//! `COMMIT` with a rollback, which SQLx reports as a success.
//!
//! SQLx keeps the server's transaction status private, so a database error
//! only marks the managed transaction *suspect*, at no cost for a transaction
//! without errors. A suspect transaction is probed before its next statement
//! and before its commit. One found ended refuses every later statement and
//! is reported as an error instead of as committed.
//!
//! A deadlock on the managed connection itself needs no probe, and MariaDB
//! gives it none: it keeps reporting an open transaction after rolling the
//! work back, so later statements would commit without the earlier ones.
//!
//! The line between the two results: where a later statement could be stored
//! without the work before it, every application gets the error; where the
//! database stores nothing of the transaction, only a strict one does.
//!
//! What a working 13.0 application may rely on changes only with
//! [`crate::Orm::set_strict_transactions`]: without it PostgreSQL's discarded
//! commit stays `Ok` and `Orm::raw` runs `COMMIT` and `ROLLBACK`, each with a
//! warning.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use sqlx_core::transaction::TransactionManager;

use crate::Error;
use crate::database::RullstDatabase;

type Manager = <RullstDatabase as sqlx::Database>::TransactionManager;
type Transaction = crate::db::Transaction<'static>;

const OPEN: u8 = 0;
const SUSPECT: u8 = 1;
const ENDED: u8 = 2;
/// The application ended the transaction with its own SQL, as 13.0 allowed,
/// so nothing about it is checked any more.
const APPLICATION: u8 = 3;

static STRICT: AtomicBool = AtomicBool::new(false);

pub(crate) fn set_strict(enabled: bool) {
    STRICT.store(enabled, Ordering::Release);
}

pub(crate) fn is_strict() -> bool {
    STRICT.load(Ordering::Acquire)
}

tokio::task_local! {
    /// The state of the managed transaction whose closure this task runs.
    static HEALTH: Health;
}

/// What is known about one managed transaction, shared by its nested levels.
#[derive(Clone, Default)]
pub(crate) struct Health(Arc<Shared>);

#[derive(Default)]
struct Shared {
    state: AtomicU8,
    /// The application sent a statement whose text the ORM cannot read while
    /// transactions were strict: this one is probed before its commit.
    unread: AtomicBool,
    cause: Mutex<Cause>,
}

/// Why a transaction cannot commit.
#[derive(Clone, Default, Debug, PartialEq, Eq)]
enum Cause {
    #[default]
    Unknown,
    /// The last statement error that was not a consequence of an earlier one.
    Statement(String),
    /// `Orm::raw` refused this statement.
    Refused(&'static str),
    /// A statement the ORM could not read ended the transaction.
    Unread,
}

impl Health {
    /// Runs the closure of the managed transaction this state belongs to.
    pub(crate) fn scope<F: Future>(&self, future: F) -> impl Future<Output = F::Output> + use<F> {
        HEALTH.scope(self.clone(), future)
    }

    fn state(&self) -> u8 {
        self.0.state.load(Ordering::Acquire)
    }

    /// Records `state`, which never goes back, and its cause.
    fn raise(&self, state: u8, cause: Option<Cause>) {
        if self.0.state.fetch_max(state, Ordering::AcqRel) < ENDED
            && let Some(cause) = cause
        {
            *self.0.cause.lock().unwrap_or_else(PoisonError::into_inner) = cause;
        }
    }

    fn cause(&self) -> Cause {
        self.0
            .cause
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Fails when `transaction` has ended, which is probed only while it is
    /// suspect.
    ///
    /// An aborted PostgreSQL transaction stays suspect until its commit,
    /// because a savepoint rollback can repair it. Its later calls fail here
    /// instead of on the server: when a `SAVEPOINT` fails, SQLx queues the
    /// rollback of the enclosing level too, which ends the transaction. Only
    /// [`ensure_open_for_statement`] lets a call through.
    ///
    /// SQLx's own depth, free to read, shows a transaction that it rolled
    /// back this way for a savepoint of the application's own.
    pub(crate) async fn verify(
        &self,
        transaction: &mut Transaction,
        driver: &str,
        before_commit: bool,
    ) -> Result<(), Error> {
        if self.state() != APPLICATION && Manager::get_transaction_depth(transaction) == 0 {
            return Err(ended(&self.cause(), driver));
        }
        if self.state() == SUSPECT {
            let open = probe(transaction, driver).await;
            if !open && !before_commit && driver == "postgres" {
                return Err(ended(&self.cause(), driver));
            }
            self.0
                .state
                .store(if open { OPEN } else { ENDED }, Ordering::Release);
        }
        if before_commit
            && self.state() == OPEN
            && self.0.unread.load(Ordering::Acquire)
            && !probe_boundary(transaction, driver).await
        {
            self.raise(ENDED, Some(Cause::Unread));
        }
        self.outcome(driver, is_strict())
    }

    /// What the caller gets. Only PostgreSQL's discarded commit, which stores
    /// nothing, keeps its 13.0 result without strict transactions.
    fn outcome(&self, driver: &str, strict: bool) -> Result<(), Error> {
        if self.state() != ENDED {
            return Ok(());
        }
        let error = ended(&self.cause(), driver);
        if strict || driver != "postgres" {
            return Err(error);
        }
        tracing::warn!(
            target: "rullst_orm",
            "Orm::transaction returns Ok as in 13.0, but {error}. With [app] behavior = \"13.1\" or Orm::set_strict_transactions(true) it returns this error"
        );
        Ok(())
    }
}

fn ended(cause: &Cause, driver: &str) -> Error {
    match cause {
        Cause::Refused(statement) => Error::Validation(format!(
            "this Orm::transaction was rolled back and nothing in it was stored: its closure went on after Orm::raw refused {statement}; return Ok from the closure to commit or Err to roll back"
        )),
        Cause::Unread => Error::DatabaseError(
            "a statement sent through execute_query! or dispatch_executor! ended this Orm::transaction (COMMIT, ROLLBACK, or DDL on MySQL/MariaDB), so what ran before it may be stored or lost and later statements may have been stored on their own; return Ok from the closure to commit or Err to roll back, or use Orm::begin_transaction for a transaction you end yourself"
                .to_string(),
        ),
        Cause::Statement(statement) if driver == "postgres" => Error::DatabaseError(format!(
            "PostgreSQL discarded this whole transaction, because its closure went on after a failed statement ({statement}); to go on after an expected error, run that statement in a nested Orm::transaction, whose savepoint undoes only it, or avoid the error (INSERT ... ON CONFLICT DO NOTHING); otherwise return the error from the closure"
        )),
        _ => Error::DatabaseError(
            "the database ended this whole transaction before its closure returned (a deadlock or another error that rolls everything back, or a statement that commits implicitly): work still open then was rolled back and no later statement runs; return the error from the closure, and after a deadlock run the whole Orm::transaction again"
                .to_string(),
        ),
    }
}

/// Records what a database error can mean for the task's managed transaction.
/// Called for every SQLx error converted to `crate::Error`, which may come
/// from another connection. It came from the managed one when that handle is
/// locked: ORM calls keep it locked while they convert their errors. A
/// closure that holds the handle itself while it converts a deadlock of
/// another connection is refused too, which stores nothing.
pub(crate) fn note_error(error: &(dyn sqlx::error::DatabaseError + 'static)) {
    let on_managed_connection = crate::CURRENT_TX
        .try_with(|transaction| transaction.try_lock().is_err())
        .unwrap_or(false);
    note(error, on_managed_connection);
}

/// Records the error of a statement that ran on the managed connection.
// Used by `execute_query!`.
#[doc(hidden)]
pub fn note_managed_result<T>(result: &Result<T, sqlx::Error>) {
    if let Err(sqlx::Error::Database(error)) = result {
        note(error.as_ref(), true);
    }
}

fn note(error: &(dyn sqlx::error::DatabaseError + 'static), on_managed_connection: bool) {
    let _ = HEALTH.try_with(|health| {
        if let Ok(driver) = crate::Orm::driver() {
            health.note(driver, error, on_managed_connection);
        }
    });
}

impl Health {
    fn note(
        &self,
        driver: &str,
        error: &(dyn sqlx::error::DatabaseError + 'static),
        on_managed_connection: bool,
    ) {
        let code = error.code();
        let number = mysql_number(&error.to_string());
        let in_migration = crate::__transaction_access::in_migration();
        let state = state_after(
            driver,
            number,
            code.as_deref(),
            on_managed_connection,
            in_migration,
        );
        // PostgreSQL answers 25P02 to every statement after the failed one.
        let consequence = code.as_deref() == Some("25P02");
        self.raise(
            state,
            (!consequence).then(|| Cause::Statement(describe(error))),
        );
    }
}

/// Names the kind of an error, without the database's text, which can quote
/// the rejected values.
fn describe(error: &(dyn sqlx::error::DatabaseError + 'static)) -> String {
    match (error.constraint(), error.code()) {
        (Some(constraint), _) => format!("constraint `{constraint}` violated"),
        (None, Some(code)) => format!("SQLSTATE {code}"),
        (None, None) => "a database error".to_string(),
    }
}

/// The error number that starts the text of a MySQL/MariaDB error, such as
/// `1213 (40001): Deadlock found`.
fn mysql_number(text: &str) -> Option<u16> {
    let end = text.find(|character: char| !character.is_ascii_digit())?;
    text.get(..end)?.parse().ok()
}

/// The state of a transaction after a database error.
///
/// MySQL/MariaDB always roll back the whole transaction for a deadlock (error
/// 1213). Its SQLSTATE says less: a trigger may `SIGNAL` 40001 and leave the
/// transaction open. Other errors of class 40, and those with the general
/// `HY000`, may have rolled it back (MariaDB's snapshot conflict 1020, a lock
/// wait timeout 1205 with `innodb_rollback_on_timeout`), so they are probed.
///
/// A MySQL/MariaDB migration's DDL has usually committed the runner's
/// transaction, which the probe cannot tell from a rollback. There only a
/// deadlock and a snapshot conflict count, so an `up()` may ignore any other
/// error, as in 13.0.
///
/// Any PostgreSQL error aborts the transaction, and on SQLite any constraint
/// may carry `ON CONFLICT ROLLBACK`.
fn state_after(
    driver: &str,
    number: Option<u16>,
    code: Option<&str>,
    on_managed_connection: bool,
    in_migration: bool,
) -> u8 {
    if driver != "mysql" {
        return SUSPECT;
    }
    if number == Some(1213) && on_managed_connection {
        return ENDED;
    }
    if in_migration && !matches!(number, Some(1213 | 1020)) {
        return OPEN;
    }
    match code {
        Some(code) if code.starts_with("40") || code == "HY000" => SUSPECT,
        _ => OPEN,
    }
}

/// Fails when the task's managed `transaction` has ended, before a statement
/// would run outside it. Costs one task-local read and SQLx's depth unless a
/// statement of the transaction failed. The caller holds the handle's lock, so a call that
/// sends nothing never waits for it.
// Used by `#[derive(Orm)]`.
#[doc(hidden)]
pub async fn ensure_open(transaction: &mut Transaction) -> Result<(), Error> {
    ensure(transaction, false).await
}

/// [`ensure_open`] before one plain statement, which PostgreSQL judges itself
/// after an error: it refuses all but those that end the transaction or go
/// back to a savepoint, which are how the application repairs it, and stores
/// nothing meanwhile.
// Used by the ORM's own `execute_query!` and `dispatch_executor!` calls.
#[doc(hidden)]
pub async fn ensure_open_for_statement(transaction: &mut Transaction) -> Result<(), Error> {
    ensure(transaction, true).await
}

/// [`ensure_open_for_statement`] before a statement of the application, whose
/// text SQLx does not let the macros read: it may end the transaction, so a
/// strict one is probed before its commit. On MySQL/MariaDB a migration is
/// exempt, whose DDL commits the runner's transaction by design.
// Used by the application's `execute_query!` and `dispatch_executor!` calls.
#[doc(hidden)]
pub async fn ensure_open_for_application(transaction: &mut Transaction) -> Result<(), Error> {
    ensure(transaction, true).await?;
    if is_strict()
        && may_end_unnoticed(
            crate::Orm::driver()?,
            crate::__transaction_access::in_migration(),
        )
    {
        let _ = HEALTH.try_with(|health| health.0.unread.store(true, Ordering::Release));
    }
    Ok(())
}

fn may_end_unnoticed(driver: &str, in_migration: bool) -> bool {
    !(in_migration && driver == "mysql")
}

async fn ensure(transaction: &mut Transaction, plain_statement: bool) -> Result<(), Error> {
    let rolled_back = Manager::get_transaction_depth(transaction) == 0;
    let suspect = HEALTH
        .try_with(|health| (rolled_back || health.state() != OPEN).then(|| health.clone()))
        .ok()
        .flatten();
    let Some(health) = suspect else {
        return Ok(());
    };
    let driver = crate::Orm::driver()?;
    if plain_statement && !rolled_back && health.state() == SUSPECT && driver == "postgres" {
        return Ok(());
    }
    Box::pin(health.verify(transaction, driver, false)).await
}

/// Runs the body of a `#[rullst_orm::test]` sandbox, whose transaction is
/// then checked like one of `Orm::transaction`.
// Used by `#[rullst_orm::test]`.
#[doc(hidden)]
pub fn watch<F: Future>(body: F) -> impl Future<Output = F::Output> {
    Health::default().scope(body)
}

/// Makes the task's managed transaction fail its later statements and its
/// commit, because `statement` was refused.
pub(crate) fn refuse(statement: &'static str) {
    let _ = HEALTH.try_with(|health| health.raise(ENDED, Some(Cause::Refused(statement))));
}

/// Records that the application's own `statement` ended the task's managed
/// transaction, whose statements and commit then behave as in 13.0.
pub(crate) fn ended_by_application(statement: &'static str) {
    let first = HEALTH
        .try_with(|health| health.0.state.swap(APPLICATION, Ordering::AcqRel) != APPLICATION)
        .unwrap_or(true);
    if first {
        tracing::warn!(
            target: "rullst_orm",
            "a raw {statement} ended the active Orm::transaction behind it, as 13.0 allows: later statements commit on their own. With [app] behavior = \"13.1\" or Orm::set_strict_transactions(true) it is refused; use Orm::begin_transaction for a transaction you end yourself"
        );
    }
}

/// How a database is asked whether a transaction is still open and usable.
#[derive(Debug, PartialEq, Eq)]
enum Probe {
    Savepoint,
    Select,
    Begin,
}

impl Probe {
    fn for_driver(driver: &str) -> Self {
        match driver {
            "mysql" => Self::Savepoint,
            "postgres" => Self::Select,
            _ => Self::Begin,
        }
    }
}

async fn probe(transaction: &mut Transaction, driver: &str) -> bool {
    match Probe::for_driver(driver) {
        Probe::Savepoint => {
            // SQLx fails a savepoint with `BeginFailed` when the server
            // answers that no transaction is open.
            if Manager::begin(&mut **transaction, None).await.is_err() {
                return false;
            }
            Manager::commit(&mut **transaction).await.is_ok()
        }
        Probe::Select => sqlx::raw_sql("SELECT 1")
            .execute(&mut **transaction)
            .await
            .is_ok(),
        Probe::Begin => {
            // SQLite refuses `BEGIN` inside a transaction.
            if sqlx::raw_sql("BEGIN")
                .execute(&mut **transaction)
                .await
                .is_err()
            {
                return true;
            }
            let _ = sqlx::raw_sql("ROLLBACK").execute(&mut **transaction).await;
            false
        }
    }
}

/// Whether `transaction`, none of whose statements failed since the last
/// probe, is still inside a transaction. PostgreSQL's [`probe`] tells only an
/// aborted transaction from the rest; outside one, its `SAVEPOINT` fails.
async fn probe_boundary(transaction: &mut Transaction, driver: &str) -> bool {
    if driver != "postgres" {
        return probe(transaction, driver).await;
    }
    sqlx::raw_sql("SAVEPOINT rullst_probe; RELEASE SAVEPOINT rullst_probe")
        .execute(&mut **transaction)
        .await
        .is_ok()
}

#[cfg(test)]
#[path = "transaction_health_tests.rs"]
mod tests;
