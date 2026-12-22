//! The statements of a MySQL/MariaDB claim, run against the server.
//!
//! The pull-request mutation gate builds all features, which selects the
//! PostgreSQL driver, so `.github/mutants-pr-exclude.txt` names this file: the
//! MySQL and MariaDB matrix tests run it.

use super::super::ClaimedOutboxEvent;
use super::super::claim::{Claim, DEAD_LETTER_REASON};
use super::{SHORT_SWEEP, SWEEP, Survey, WINDOWS, dead_letter_sql, lock_sql, padded, survey_sql};
use crate::db::Transaction;
use crate::{Error, Orm, RullstPool};

impl Claim<'_> {
    /// One claim. The outer error is one of the pool, as in
    /// [`retry_deadlocks`](super::super::claim::retry_deadlocks).
    pub(in crate::outbox) async fn attempt_mysql(
        &self,
    ) -> Result<Result<Option<ClaimedOutboxEvent>, sqlx::Error>, Error> {
        for window in WINDOWS {
            let survey = match self.survey(window).await? {
                Ok(survey) => survey,
                Err(error) => return Ok(Err(error)),
            };
            if survey.eligible.is_empty() {
                return Ok(Ok(None));
            }
            let mut transaction = Orm::begin_transaction().await?;
            let now = self.clock.now();
            let locked = sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(lock_sql(window)));
            let locked = padded(&survey.eligible, 2 * window)
                .fold(locked, |query, id| query.bind(id))
                .bind(self.stream)
                .bind(self.max_attempts)
                .bind(now)
                .bind(now)
                .fetch_optional(&mut *transaction)
                .await;
            match locked {
                Ok(Some(id)) => return Ok(self.claim_locked(transaction, id, now).await),
                Ok(None) => {
                    if let Err(error) = transaction.rollback().await {
                        return Ok(Err(error));
                    }
                }
                Err(error) => return Ok(Err(error)),
            }
            if !survey.more {
                break;
            }
        }
        Ok(Ok(None))
    }

    /// Claims the row `id`, which `transaction` has locked, and commits.
    async fn claim_locked(
        &self,
        mut transaction: Transaction<'_>,
        id: i64,
        now: i64,
    ) -> Result<Option<ClaimedOutboxEvent>, sqlx::Error> {
        let outcome = self.take(&mut transaction, id, now).await?;
        Self::finish(transaction, outcome).await
    }

    /// Dead-letters every exhausted row, then returns the eligible ones.
    async fn survey(&self, window: usize) -> Result<Result<Survey, sqlx::Error>, Error> {
        let pool = Orm::pool()?;
        loop {
            let now = self.clock.now();
            let rows = sqlx::query_as::<_, (i64, i64)>(sqlx::AssertSqlSafe(survey_sql(window)))
                .bind(self.stream)
                .bind(self.max_attempts)
                .bind(self.stream)
                .bind(self.max_attempts)
                .bind(now)
                .bind(self.stream)
                .bind(now)
                .bind(self.max_attempts)
                .bind(self.stream)
                .bind(now)
                .bind(self.max_attempts)
                .fetch_all(pool)
                .await;
            let survey = match rows {
                Ok(rows) => Survey::of(rows, window),
                Err(error) => return Ok(Err(error)),
            };
            if survey.exhausted.is_empty() {
                return Ok(Ok(survey));
            }
            // None moved: another worker did it, or a proxy sent the read to
            // a lagging replica, which reading again at once would repeat.
            match self.dead_letter(pool, &survey.exhausted, now).await {
                Ok(0) => return Ok(Ok(survey)),
                Ok(_) => {}
                Err(error) => return Ok(Err(error)),
            }
        }
    }

    /// Moves the rows of `ids` that are still exhausted, in statements that
    /// each commit; returns how many.
    async fn dead_letter(
        &self,
        pool: &RullstPool,
        ids: &[i64],
        now: i64,
    ) -> Result<u64, sqlx::Error> {
        let mut moved = 0;
        for chunk in ids.chunks(SWEEP) {
            let count = if chunk.len() > SHORT_SWEEP {
                SWEEP
            } else {
                SHORT_SWEEP
            };
            let statement =
                sqlx::query(sqlx::AssertSqlSafe(dead_letter_sql(count))).bind(DEAD_LETTER_REASON);
            moved += padded(chunk, count)
                .fold(statement, |query, id| query.bind(id))
                .bind(self.stream)
                .bind(self.max_attempts)
                .bind(now)
                .execute(pool)
                .await?
                .rows_affected();
        }
        Ok(moved)
    }
}
