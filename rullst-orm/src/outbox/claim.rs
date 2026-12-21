//! The claim transaction of [`super::Outbox::claim_next`].
//!
//! Each statement fixes `stream` and `status`, so with the claim indexes a
//! claim reads the rows it dead-letters and the rows before its candidate,
//! never the delivered or dead-lettered history. Without those indexes (a
//! table created before 13.1.0 whose `Outbox::install` has not run again)
//! the same statements are correct and slower.

use super::ClaimedOutboxEvent;
use super::sql::*;
use crate::Error;
use crate::db::Transaction;

const DEAD_LETTER_REASON: &str = "claim attempt limit reached";

/// What one claim transaction found; the caller commits or rolls back.
pub(super) enum Outcome {
    /// The row was claimed: commit.
    Claimed(ClaimedOutboxEvent),
    /// Nothing is eligible: commit the dead-letter updates.
    NoCandidate,
    /// The candidate changed before the claim update: roll back.
    Lost,
}

/// One claim attempt; `claim_key` and `claim_expires_at_epoch` are the new
/// lease.
pub(super) struct Claim<'a> {
    pub(super) driver: &'a str,
    pub(super) stream: &'a str,
    pub(super) worker_id: &'a str,
    pub(super) now_epoch_seconds: i64,
    pub(super) claim_key: &'a str,
    pub(super) claim_expires_at_epoch: i64,
    pub(super) max_attempts: i32,
}

impl Claim<'_> {
    pub(super) async fn run(&self, transaction: &mut Transaction<'_>) -> Result<Outcome, Error> {
        self.dead_letter_exhausted(transaction).await?;
        let Some(id) = self.candidate(transaction).await? else {
            return Ok(Outcome::NoCandidate);
        };
        let postgres = self.driver == "postgres";
        let update_sql = if postgres {
            POSTGRES_CLAIM_UPDATE
        } else {
            PORTABLE_CLAIM_UPDATE
        };
        let claimed = sqlx::query(update_sql)
            .bind("processing")
            .bind(self.worker_id)
            .bind(self.claim_key)
            .bind(self.claim_expires_at_epoch)
            .bind("")
            .bind(id)
            .bind(self.stream)
            .bind("pending")
            .bind(self.now_epoch_seconds)
            .bind("processing")
            .bind(self.now_epoch_seconds)
            .bind(self.max_attempts)
            .execute(&mut **transaction)
            .await?
            .rows_affected()
            == 1;
        if !claimed {
            return Ok(Outcome::Lost);
        }
        let fetch_sql = if postgres {
            POSTGRES_CLAIM_FETCH
        } else {
            PORTABLE_CLAIM_FETCH
        };
        let event = sqlx::query_as::<_, ClaimedOutboxEvent>(fetch_sql)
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
    async fn dead_letter_exhausted(&self, transaction: &mut Transaction<'_>) -> Result<(), Error> {
        let postgres = self.driver == "postgres";
        let pending_sql = if postgres {
            POSTGRES_EXHAUST_PENDING
        } else {
            PORTABLE_EXHAUST_PENDING
        };
        sqlx::query(pending_sql)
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
        let expired_sql = if postgres {
            POSTGRES_EXHAUST_EXPIRED
        } else {
            PORTABLE_EXHAUST_EXPIRED
        };
        sqlx::query(expired_sql)
            .bind("dead_letter")
            .bind("")
            .bind("")
            .bind(0_i64)
            .bind(DEAD_LETTER_REASON)
            .bind(self.stream)
            .bind("processing")
            .bind(self.max_attempts)
            .bind(self.now_epoch_seconds)
            .execute(&mut **transaction)
            .await?;
        Ok(())
    }

    /// The lowest eligible id: a pending row available now or a processing
    /// row whose lease expired, below the attempt limit. On PostgreSQL and
    /// MySQL rows locked by a concurrent claim are skipped.
    async fn candidate(&self, transaction: &mut Transaction<'_>) -> Result<Option<i64>, Error> {
        let (expired_sql, pending_sql) = match self.driver {
            "postgres" => (POSTGRES_EXPIRED_CANDIDATE, POSTGRES_PENDING_CANDIDATE),
            "mysql" => (MYSQL_EXPIRED_CANDIDATE, MYSQL_PENDING_CANDIDATE),
            _ => (SQLITE_EXPIRED_CANDIDATE, SQLITE_PENDING_CANDIDATE),
        };
        let expired = sqlx::query_scalar::<_, i64>(expired_sql)
            .bind(self.stream)
            .bind(self.now_epoch_seconds)
            .bind(self.max_attempts)
            .fetch_optional(&mut **transaction)
            .await?;
        let pending = sqlx::query_scalar::<_, i64>(pending_sql)
            .bind(self.stream)
            .bind(self.now_epoch_seconds)
            .bind(self.max_attempts)
            .bind(expired.unwrap_or(i64::MAX))
            .fetch_optional(&mut **transaction)
            .await?;
        Ok(pending.or(expired))
    }
}
