//! The claim transaction of [`super::Outbox::claim_next`].
//!
//! Each statement fixes `stream` and `status`, so with the claim indexes a
//! claim reads the rows it dead-letters and the rows before its candidate,
//! never the delivered or dead-lettered history. Without those indexes (a
//! table created before 13.1.0 whose `Outbox::install` has not run again)
//! the same statements are correct and slower.

use super::ClaimedOutboxEvent;
use super::sql::ClaimStatements;
use crate::db::Transaction;
use crate::{Error, Orm};
use std::time::Duration;

pub(super) const DEAD_LETTER_REASON: &str = "claim attempt limit reached";

/// Retries of a claim, acknowledgement or failure that InnoDB chose as a
/// deadlock victim (MySQL and MariaDB error 1213, SQLSTATE `40001`).
pub(super) const DEADLOCK_RETRIES: u32 = 3;

/// Whether a lease operation that failed with `sqlstate` on `driver` runs
/// again after `retries` earlier retries. InnoDB rolls the whole victim
/// transaction back, so running it again is safe.
pub(super) fn retries_deadlock(driver: &str, sqlstate: Option<&str>, retries: u32) -> bool {
    driver == "mysql" && sqlstate == Some("40001") && retries < DEADLOCK_RETRIES
}

/// Runs `attempt` again while it fails with a deadlock that
/// [`retries_deadlock`] retries. Its outer error (opening a transaction) is
/// returned at once.
pub(super) async fn retry_deadlocks<T, F>(
    driver: &str,
    mut attempt: impl FnMut() -> F,
) -> Result<T, Error>
where
    F: Future<Output = Result<Result<T, sqlx::Error>, Error>>,
{
    let mut retries = 0_u32;
    loop {
        match attempt().await? {
            Ok(value) => return Ok(value),
            Err(error) if retries_deadlock(driver, sqlstate(&error).as_deref(), retries) => {
                tokio::time::sleep(retry_pause(rand::random(), retries)).await;
                retries = retries.saturating_add(1);
            }
            Err(error) => return Err(error.into()),
        }
    }
}

/// The SQLSTATE of a database error.
pub(super) fn sqlstate(error: &sqlx::Error) -> Option<String> {
    match error {
        sqlx::Error::Database(database) => database.code().map(|code| code.into_owned()),
        _ => None,
    }
}

/// The pause before retry number `retries + 1`: 5 to 50 ms spread by
/// `random`, so the transactions that deadlocked do not collide again in
/// step, doubled for each earlier retry (at most 200 ms before the third).
pub(super) fn retry_pause(random: u8, retries: u32) -> Duration {
    Duration::from_millis((5 + u64::from(random % 46)) << retries.min(2))
}

/// What one claim transaction found; the caller commits or rolls back.
pub(super) enum Outcome {
    /// The row was claimed: commit.
    Claimed(ClaimedOutboxEvent),
    /// Nothing is eligible: commit the dead-letter updates.
    NoCandidate,
    /// The candidate changed before the claim update: roll back.
    Lost,
}

/// The time a claim goes by. The claim reads it again once it has
/// dead-lettered the exhausted rows, which can take seconds for a long
/// backlog: the lease it returns starts then.
#[derive(Clone, Copy)]
pub(super) struct Clock {
    pub(super) started: i64,
    /// Stays at `started`, for tests.
    pub(super) fixed: bool,
}

impl Clock {
    pub(super) fn now(self) -> i64 {
        if self.fixed {
            return self.started;
        }
        super::unix_now().unwrap_or(self.started)
    }
}

/// One claim attempt; `claim_key` is the new lease's token.
pub(super) struct Claim<'a> {
    pub(super) driver: &'a str,
    pub(super) sql: ClaimStatements,
    pub(super) stream: &'a str,
    pub(super) worker_id: &'a str,
    pub(super) clock: Clock,
    pub(super) lease_seconds: i64,
    pub(super) claim_key: &'a str,
    pub(super) max_attempts: i32,
}

impl Claim<'_> {
    /// Runs the claim in its own transaction, again after a deadlock on
    /// MySQL/MariaDB up to [`DEADLOCK_RETRIES`] times.
    pub(super) async fn commit(&self) -> Result<Option<ClaimedOutboxEvent>, Error> {
        retry_deadlocks(self.driver, || async {
            if self.driver == "mysql" {
                return self.attempt_mysql().await;
            }
            let transaction = Orm::begin_transaction().await?;
            Ok(self.attempt(transaction).await)
        })
        .await
    }

    /// One claim transaction; on an error, dropping `transaction` rolls it
    /// back.
    async fn attempt(
        &self,
        mut transaction: Transaction<'_>,
    ) -> Result<Option<ClaimedOutboxEvent>, sqlx::Error> {
        let outcome = self.run(&mut transaction).await?;
        Self::finish(transaction, outcome).await
    }

    /// Ends the transaction as `outcome` asks.
    pub(super) async fn finish(
        transaction: Transaction<'_>,
        outcome: Outcome,
    ) -> Result<Option<ClaimedOutboxEvent>, sqlx::Error> {
        match outcome {
            Outcome::Claimed(event) => {
                transaction.commit().await?;
                Ok(Some(event))
            }
            Outcome::NoCandidate => {
                transaction.commit().await?;
                Ok(None)
            }
            Outcome::Lost => {
                transaction.rollback().await?;
                Ok(None)
            }
        }
    }

    async fn run(&self, transaction: &mut Transaction<'_>) -> Result<Outcome, sqlx::Error> {
        self.dead_letter_exhausted(transaction).await?;
        let now = self.clock.now();
        let Some(id) = self.candidate(transaction, now).await? else {
            return Ok(Outcome::NoCandidate);
        };
        self.take(transaction, id, now).await
    }

    /// Claims the row `id`, which `transaction` has locked, from `now` on.
    pub(super) async fn take(
        &self,
        transaction: &mut Transaction<'_>,
        id: i64,
        now: i64,
    ) -> Result<Outcome, sqlx::Error> {
        let claimed = sqlx::query(self.sql.update)
            .bind("processing")
            .bind(self.worker_id)
            .bind(self.claim_key)
            .bind(now.saturating_add(self.lease_seconds))
            .bind("")
            .bind(id)
            .bind(self.stream)
            .bind("pending")
            .bind(now)
            .bind("processing")
            .bind(now)
            .bind(self.max_attempts)
            .execute(&mut **transaction)
            .await?
            .rows_affected()
            == 1;
        if !claimed {
            return Ok(Outcome::Lost);
        }
        let event = sqlx::query_as::<_, ClaimedOutboxEvent>(self.sql.fetch)
            .bind(id)
            .bind(self.stream)
            .bind("processing")
            .bind(self.claim_key)
            .fetch_one(&mut **transaction)
            .await?;
        Ok(Outcome::Claimed(event))
    }

    /// Moves every row of the stream that reached the attempt limit to
    /// `dead_letter`: pending rows (whatever their `available_at_epoch`)
    /// and processing rows whose lease expired.
    async fn dead_letter_exhausted(
        &self,
        transaction: &mut Transaction<'_>,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(self.sql.exhaust_pending)
            .bind("dead_letter")
            .bind("")
            .bind("")
            .bind(0_i64)
            .bind(DEAD_LETTER_REASON)
            .bind(self.stream)
            .bind("pending")
            .bind(self.max_attempts)
            .execute(&mut **transaction)
            .await?;
        sqlx::query(self.sql.exhaust_expired)
            .bind("dead_letter")
            .bind("")
            .bind("")
            .bind(0_i64)
            .bind(DEAD_LETTER_REASON)
            .bind(self.stream)
            .bind("processing")
            .bind(self.max_attempts)
            .bind(self.clock.now())
            .execute(&mut **transaction)
            .await?;
        Ok(())
    }

    /// The lowest eligible id: a pending row available now or a processing
    /// row whose lease expired, below the attempt limit. On PostgreSQL and
    /// MySQL rows locked by a concurrent claim are skipped.
    async fn candidate(
        &self,
        transaction: &mut Transaction<'_>,
        now: i64,
    ) -> Result<Option<i64>, sqlx::Error> {
        let expired = sqlx::query_scalar::<_, i64>(self.sql.expired_candidate)
            .bind(self.stream)
            .bind(now)
            .bind(self.max_attempts)
            .fetch_optional(&mut **transaction)
            .await?;
        let pending = sqlx::query_scalar::<_, i64>(self.sql.pending_candidate)
            .bind(self.stream)
            .bind(now)
            .bind(self.max_attempts)
            .bind(expired.unwrap_or(i64::MAX))
            .fetch_optional(&mut **transaction)
            .await?;
        Ok(pending.or(expired))
    }
}
