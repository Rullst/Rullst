//! Detects a managed transaction that the database ended on its own.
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
//! (MySQL/MariaDB and SQLite) and before its commit (all three). One found
//! ended refuses every later statement and is reported as an error instead of
//! as committed.
//!
//! A deadlock on the managed connection itself needs no probe, and MariaDB
//! gives it none: it keeps reporting an open transaction after rolling the
//! work back, so later statements would commit without the earlier ones.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use sqlx_core::transaction::TransactionManager;

use crate::database::RullstDatabase;

type Manager = <RullstDatabase as sqlx::Database>::TransactionManager;

const OPEN: u8 = 0;
const SUSPECT: u8 = 1;
const ENDED: u8 = 2;

tokio::task_local! {
    /// The state of the managed transaction whose closure this task runs.
    static HEALTH: Health;
}

/// What is known about one managed transaction, shared by its nested levels.
#[derive(Clone, Default)]
pub(crate) struct Health(Arc<AtomicU8>);

impl Health {
    /// Runs the closure of the managed transaction this state belongs to.
    pub(crate) fn scope<F: Future>(&self, future: F) -> impl Future<Output = F::Output> {
        HEALTH.scope(self.clone(), future)
    }

    fn state(&self) -> u8 {
        self.0.load(Ordering::Acquire)
    }

    /// Records `state`; an ended transaction stays ended.
    fn raise(&self, state: u8) {
        self.0.fetch_max(state, Ordering::AcqRel);
    }

    /// Fails when the database has ended `transaction`, which is probed only
    /// while it is suspect, and on PostgreSQL only `before_commit`: it refuses
    /// later statements itself, and a savepoint rollback repairs the
    /// transaction.
    pub(crate) async fn verify(
        &self,
        transaction: &mut crate::db::Transaction<'static>,
        driver: &str,
        before_commit: bool,
    ) -> Result<(), crate::Error> {
        // A `SAVEPOINT` that fails makes SQLx queue the rollback of the whole
        // transaction too, which leaves its own depth at zero.
        if self.state() == SUSPECT && Manager::get_transaction_depth(transaction) == 0 {
            self.raise(ENDED);
        }
        if self.state() == SUSPECT && (before_commit || driver != "postgres") {
            let open = probe(transaction, driver).await;
            self.0
                .store(if open { OPEN } else { ENDED }, Ordering::Release);
        }
        if self.state() == ENDED {
            return Err(ended());
        }
        Ok(())
    }
}

fn ended() -> crate::Error {
    crate::Error::DatabaseError(
        "the database rolled back this whole transaction after one of its statements failed (for example a deadlock), so nothing in it was committed and no later statement runs; return the error from the Orm::transaction closure and run the whole transaction again"
            .to_string(),
    )
}

/// Records what a database error can mean for the task's managed transaction.
/// Called for every SQLx error converted to `crate::Error`, which may come
/// from another connection. It came from the managed one when that handle is
/// locked: ORM calls keep it locked while they convert their errors.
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
            health.raise(state_after(
                driver,
                error.code().as_deref(),
                on_managed_connection,
            ));
        }
    });
}

/// The state of a transaction after a database error with this SQLSTATE
/// (SQLite: result code). MySQL/MariaDB roll back the whole transaction for
/// class 40 (deadlock 1213, replication conflicts) and, when
/// `innodb_rollback_on_timeout` is on, for the lock wait timeout 1205, whose
/// SQLSTATE is the general `HY000`. Any PostgreSQL error aborts it, and on
/// SQLite any constraint may carry `ON CONFLICT ROLLBACK`.
fn state_after(driver: &str, code: Option<&str>, on_managed_connection: bool) -> u8 {
    if driver != "mysql" {
        return SUSPECT;
    }
    match code {
        Some(code) if code.starts_with("40") && on_managed_connection => ENDED,
        Some(code) if code.starts_with("40") || code == "HY000" => SUSPECT,
        _ => OPEN,
    }
}

/// Fails when the database has ended the task's managed transaction, before
/// a statement would run outside it. Costs one task-local read unless a
/// statement of the transaction failed.
// Used by `#[derive(Orm)]`, `execute_query!` and `dispatch_executor!`.
#[doc(hidden)]
pub async fn ensure_open() -> Result<(), crate::Error> {
    let suspect = HEALTH
        .try_with(|health| (health.state() != OPEN).then(|| health.clone()))
        .ok()
        .flatten();
    let Some(health) = suspect else {
        return Ok(());
    };
    let driver = crate::Orm::driver()?;
    let Ok(transaction) = crate::CURRENT_TX.try_with(Clone::clone) else {
        return Ok(());
    };
    // Boxed: a generic caller that awaits the borrowed lock would not be
    // `Send` for every lifetime.
    Box::pin(async move {
        match transaction.lock_owned().await.as_mut() {
            Some(transaction) => health.verify(transaction, driver, false).await,
            None => Ok(()),
        }
    })
    .await
}

/// Asks the server whether `transaction` is still open and usable.
async fn probe(transaction: &mut crate::db::Transaction<'static>, driver: &str) -> bool {
    match driver {
        "mysql" => {
            // SQLx fails a savepoint with `BeginFailed` when the server
            // answers that no transaction is open.
            if Manager::begin(&mut **transaction, None).await.is_err() {
                return false;
            }
            Manager::commit(&mut **transaction).await.is_ok()
        }
        "postgres" => sqlx::raw_sql("SELECT 1")
            .execute(&mut **transaction)
            .await
            .is_ok(),
        _ => {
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

#[cfg(test)]
#[path = "transaction_health_tests.rs"]
mod tests;
