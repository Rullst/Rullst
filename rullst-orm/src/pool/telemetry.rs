//! Transaction spans and outcomes for the global ORM facade.

use futures::future::BoxFuture;

use super::Orm;
use super::savepoint::{self, ManagedSavepoint, SharedTransaction};
use crate::post_commit::PostCommitScope;
use crate::transaction_health::Health;

impl Orm {
    /// Opens a transaction under a secret-free tracing span.
    ///
    /// Dropping the returned future while the server is answering `BEGIN`
    /// (a disconnected client, a timeout, a `select!`) does not return the
    /// connection to the pool inside a transaction: on PostgreSQL and MySQL
    /// the `BEGIN` round trip runs in its own task, whose transaction is
    /// rolled back when nobody receives it.
    ///
    /// The caller ends this transaction, so the checks of
    /// [`Orm::transaction`] do not cover it: after an ignored deadlock its
    /// later statements commit on their own, and PostgreSQL's discarded
    /// commit returns `Ok`. Prefer [`Orm::transaction`].
    #[tracing::instrument(
        name = "rullst.orm.transaction.begin",
        target = "rullst_orm",
        fields(orm.driver = tracing::field::Empty)
    )]
    pub async fn begin_transaction() -> Result<crate::db::Transaction<'static>, crate::Error> {
        Self::record_driver();
        let pool = Self::pool()?;
        let in_task = super::begin::begins_in_task(Self::try_driver()?);
        super::begin::begin(pool, in_task).await
    }

    /// Executes a closure inside an isolated transaction and records its final
    /// commit or rollback outcome without recording SQL, bindings, or errors.
    ///
    /// Called while another managed transaction is active on the same task,
    /// the closure joins that transaction through a savepoint and receives the
    /// same shared handle: an `Err` rolls back only the nested work, while a
    /// success releases the savepoint so the work commits (or rolls back) with
    /// the outer transaction. `after_commit` callbacks registered inside it
    /// are promoted to the outer commit boundary on success and discarded on
    /// failure. Do not hold the shared handle's lock across a nested call.
    ///
    /// Sibling nested calls (for example futures joined on one task) take
    /// turns: each opens its savepoint only after the previous sibling's
    /// savepoint was released or rolled back. A savepoint left open, for
    /// example by a nested future cancelled while another operation held the
    /// connection, makes the enclosing level fail closed: the managed
    /// transaction then rolls back and returns an error instead of committing.
    ///
    /// The transaction belongs to the task that runs the closure. Work started
    /// with `tokio::spawn` (or on another thread) does not inherit it: its
    /// statements commit on their own, even when this call rolls back. Run
    /// concurrent work of one transaction with `tokio::join!`, and start code
    /// that must be part of a transaction with
    /// [`Orm::ensure_in_transaction`], which fails there.
    ///
    /// The database can end the whole transaction because one statement
    /// failed: MySQL/MariaDB for a deadlock, SQLite for `ON CONFLICT
    /// ROLLBACK`. A closure that ignores such an error cannot go on: later
    /// ORM calls and the final commit return an error. On PostgreSQL
    /// later ORM calls fail after any error and nothing is stored; the call then
    /// returns `Ok`, as in 13.0, with a warning, or an error once
    /// [`Orm::set_strict_transactions`] is on. That switch also makes
    /// `Orm::raw` refuse `COMMIT`, `ROLLBACK` and, on MySQL/MariaDB, `BEGIN`
    /// inside the closure, which end the transaction behind this call.
    ///
    /// Not detected: statements that commit implicitly, such as DDL on
    /// MySQL/MariaDB, and errors of statements run with SQLx on the shared
    /// handle. After a deadlock, a statement run with SQLx on that handle
    /// commits on its own, also when this call then returns an error.
    ///
    /// The returned future is `Send` when `R` and `E` are, so the call can be
    /// nested in another transaction closure or run in a spawned task.
    ///
    /// # Errors
    ///
    /// An `Err` returned by the closure reaches the caller unchanged after the
    /// rollback, so a [`UniqueViolation`](crate::Error::UniqueViolation),
    /// [`ForeignKeyViolation`](crate::Error::ForeignKeyViolation) or the
    /// application's own error type keeps its variant. Failures of the
    /// transaction itself (begin, savepoint, commit, post-commit effects) are
    /// [`crate::Error`]s converted with `E::from`; a commit rejected by a
    /// deferred constraint is a typed violation too. Only when the rollback
    /// after a failed closure also fails does the call return
    /// `E::from(Error::DatabaseError(..))`, naming both failures.
    ///
    /// ```rust,no_run
    /// use rullst_orm::{Error, Orm};
    ///
    /// #[derive(Debug)]
    /// enum AppError {
    ///     Orm(Error),
    ///     EmailTaken,
    /// }
    ///
    /// impl From<Error> for AppError {
    ///     fn from(error: Error) -> Self {
    ///         Self::Orm(error)
    ///     }
    /// }
    ///
    /// impl std::fmt::Display for AppError {
    ///     fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    ///         match self {
    ///             Self::Orm(error) => error.fmt(f),
    ///             Self::EmailTaken => f.write_str("email already registered"),
    ///         }
    ///     }
    /// }
    ///
    /// async fn register(email: String) -> Result<u64, AppError> {
    ///     Orm::transaction(move |_| {
    ///         Box::pin(async move {
    ///             let inserted = Orm::raw("INSERT INTO members (email) VALUES (?)")
    ///                 .bind(email)
    ///                 .execute()
    ///                 .await;
    ///             match inserted {
    ///                 Err(Error::UniqueViolation { .. }) => Err(AppError::EmailTaken),
    ///                 other => Ok(other?),
    ///             }
    ///         })
    ///     })
    ///     .await
    /// }
    /// ```
    #[tracing::instrument(
        name = "rullst.orm.transaction",
        target = "rullst_orm",
        skip(f),
        fields(
            orm.driver = tracing::field::Empty,
            orm.outcome = tracing::field::Empty
        )
    )]
    pub async fn transaction<F, R, E>(f: F) -> Result<R, E>
    where
        F: FnOnce(
                SharedTransaction,
            )
                -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<R, E>> + Send>>
            + Send,
        E: From<crate::Error> + std::fmt::Display,
    {
        Self::record_driver();
        crate::__transaction_access::ensure_allowed()?;
        // Lock-holding steps run in non-generic boxed futures: a generic
        // future that awaits a borrowed lock is rejected by rustc as "Send is
        // not general enough", which would forbid nesting this call.
        let nested = match crate::CURRENT_TX.try_with(Clone::clone) {
            Ok(outer) => ManagedSavepoint::begin(outer.clone())
                .await?
                .map(|savepoint| (outer, savepoint)),
            Err(_) => None,
        };
        let (transaction, savepoint) = match nested {
            Some((outer, savepoint)) => (outer, Some(savepoint)),
            None => {
                let tx = Self::begin_transaction().await?;
                (std::sync::Arc::new(tokio::sync::Mutex::new(Some(tx))), None)
            }
        };

        let post_commit = PostCommitScope::new();
        let health = Health::default();
        // Each closure runs as a level whose own nested calls take turns.
        let closure = savepoint::run_level(transaction.clone(), f(transaction.clone()));
        let result = match savepoint {
            // The nested closure already runs inside the outer task scope.
            Some(_) => post_commit.scope(closure).await,
            None => {
                post_commit
                    .scope(health.scope(crate::CURRENT_TX.scope(transaction.clone(), closure)))
                    .await
            }
        };
        let failure = result.as_ref().err().map(ToString::to_string);
        let finished = match savepoint {
            Some(savepoint) => finish_savepoint(savepoint, post_commit, failure).await,
            None => finish_transaction(transaction, post_commit, health, failure).await,
        };
        // A failed commit, release or rollback replaces the closure's result;
        // otherwise the closure's own value or error reaches the caller.
        finished?;
        result
    }

    /// Makes [`Orm::transaction`] report what 13.0 let pass (off by default;
    /// added in 13.1.0-rc.2):
    ///
    /// - on PostgreSQL, a closure that ignores a failed statement and returns
    ///   `Ok` gets `DatabaseError` instead of `Ok`, because PostgreSQL
    ///   stores nothing of that transaction. Run a statement that may fail in
    ///   a nested `Orm::transaction`, or use `INSERT ... ON CONFLICT`;
    /// - [`Orm::raw`] refuses `COMMIT`, `ROLLBACK`, `END`, `ABORT`, `PREPARE
    ///   TRANSACTION` and, on MySQL/MariaDB, `BEGIN` and `START TRANSACTION`
    ///   inside the closure with `Validation`, and that transaction does not
    ///   commit;
    /// - one sent through `execute_query!` or `dispatch_executor!`, whose
    ///   text the ORM cannot read, is found before the commit, at the cost
    ///   of one more question to the database, and the call returns
    ///   `DatabaseError`; later statements may already be stored. `AND CHAIN`
    ///   there, and any control sent with SQLx on the shared handle, is not
    ///   detected.
    ///
    /// Off, all keep their 13.0 result; the first two log a warning. `Server` and
    /// Artisan turn it on for `[app] behavior = "13.1"`
    /// ([`OrmConfig::with_strict_transactions`](super::OrmConfig::with_strict_transactions) in code); a call after they
    /// open the pool replaces that.
    pub fn set_strict_transactions(enabled: bool) {
        crate::transaction_health::set_strict(enabled);
    }

    /// Fails with [`Error::Validation`](crate::Error::Validation) unless this
    /// task runs inside [`Orm::transaction`] (or a `#[rullst_orm::test]`
    /// sandbox), whose rollback also undoes the ORM calls that follow.
    ///
    /// Call it first in code that must be atomic with its caller: it turns a
    /// missing transaction, or one lost through `tokio::spawn`, into an error
    /// instead of writes that commit on their own. It sends no statement.
    pub fn ensure_in_transaction() -> Result<(), crate::Error> {
        if crate::__transaction_access::in_managed_transaction() {
            return Ok(());
        }
        Err(crate::Error::Validation(
            "this code must run inside Orm::transaction, but no managed transaction is active on this task; a task started with tokio::spawn does not inherit its caller's transaction"
                .to_string(),
        ))
    }

    fn record_driver() {
        if let Ok(driver) = Self::try_driver() {
            tracing::Span::current().record("orm.driver", driver);
        }
    }
}

fn record_outcome(outcome: &'static str) {
    tracing::Span::current().record("orm.outcome", outcome);
}

/// Commits (after a successful closure) or rolls back the owned transaction.
/// `Ok` means the requested outcome happened; after a failed closure (whose
/// message `failure` holds) that is a completed rollback, and the caller
/// returns the closure's own error.
fn finish_transaction(
    transaction: SharedTransaction,
    post_commit: PostCommitScope,
    health: Health,
    failure: Option<String>,
) -> BoxFuture<'static, Result<(), crate::Error>> {
    Box::pin(async move {
        let owned = transaction.lock_owned().await.take();
        let Some(mut owned) = owned else {
            let (outcome, action) = if failure.is_some() {
                ("rollback_ownership_missing", "rollback")
            } else {
                ("commit_ownership_missing", "commit")
            };
            record_outcome(outcome);
            return Err(crate::Error::Internal(format!(
                "managed transaction ownership was removed before automatic {action}"
            )));
        };
        // Committing a transaction the database already rolled back can
        // succeed without storing anything.
        if failure.is_none()
            && let Err(error) = health.verify(&mut owned, Orm::driver()?, true).await
        {
            // Ends an aborted PostgreSQL transaction and one with a refused
            // statement; the others are over. `error` says nothing was
            // stored either way: dropping `owned` queues what failed here,
            // and the pool closes a connection still inside a transaction.
            if savepoint::unwind_leaked(&mut owned).await.is_ok() {
                let _ = owned.rollback().await;
            }
            record_outcome("rolled_back_unusable");
            return Err(error);
        }
        // SQLx commits or rolls back only the innermost open level, so a
        // savepoint left open would return the connection to the pool inside
        // the transaction. Its partial work is discarded, never committed.
        let leaked = match savepoint::unwind_leaked(&mut owned).await {
            Ok(leaked) => leaked,
            Err(unwind_error) => {
                // Dropping `owned` queues the remaining rollback, and the pool
                // closes a connection that is still inside a transaction.
                drop(owned);
                record_outcome("rollback_failed");
                let failure = failure.map_or_else(String::new, |error| format!("{error}; "));
                return Err(crate::Error::DatabaseError(format!(
                    "Transaction failed: {failure}rolling back a nested savepoint left open also failed: {unwind_error}",
                )));
            }
        };
        if let Some(error) = failure {
            if let Err(rollback_error) = owned.rollback().await {
                record_outcome("rollback_failed");
                return Err(crate::Error::DatabaseError(format!(
                    "Transaction failed: {error}; rollback also failed: {rollback_error}",
                )));
            }
            record_outcome("rolled_back");
            return Ok(());
        }
        if leaked {
            if let Err(rollback_error) = owned.rollback().await {
                record_outcome("rollback_failed");
                return Err(crate::Error::DatabaseError(format!(
                    "a nested savepoint was left open and the transaction rollback failed: {rollback_error}",
                )));
            }
            record_outcome("rolled_back_unbalanced");
            return Err(crate::Error::Internal(
                "a nested transaction savepoint was left open, so the managed transaction was rolled back instead of committed"
                    .to_string(),
            ));
        }
        if let Err(error) = owned.commit().await {
            record_outcome("commit_failed");
            return Err(error.into());
        }
        if let Err(error) = post_commit.commit().await {
            record_outcome("committed_post_commit_failed");
            return Err(error);
        }
        record_outcome("committed");
        Ok(())
    })
}

/// Releases the savepoint and promotes its callbacks to the enclosing commit
/// boundary, or rolls the savepoint back and discards them. As with
/// [`finish_transaction`], `Ok` after a failed closure means a completed
/// rollback.
fn finish_savepoint(
    mut savepoint: ManagedSavepoint,
    post_commit: PostCommitScope,
    failure: Option<String>,
) -> BoxFuture<'static, Result<(), crate::Error>> {
    Box::pin(async move {
        if let Some(error) = failure {
            drop(post_commit);
            if let Err(rollback_error) = savepoint.rollback().await {
                record_outcome("savepoint_rollback_failed");
                return Err(crate::Error::DatabaseError(format!(
                    "Transaction failed: {error}; savepoint rollback also failed: {rollback_error}",
                )));
            }
            record_outcome("savepoint_rolled_back");
            return Ok(());
        }
        if let Err(error) = savepoint.release().await {
            record_outcome("savepoint_release_failed");
            return Err(error);
        }
        if let Err(error) = post_commit.promote_to_parent().await {
            record_outcome("savepoint_released_post_commit_failed");
            return Err(error);
        }
        record_outcome("savepoint_released");
        Ok(())
    })
}
