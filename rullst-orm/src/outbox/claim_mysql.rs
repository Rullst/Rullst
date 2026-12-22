//! The claim on MySQL and MariaDB, which takes no range lock.
//!
//! Under InnoDB's default REPEATABLE READ a locking scan of a status range
//! also locks the gaps and the rows it rejects, and a claim or
//! acknowledgement then moves its own row's index entries into such a gap:
//! concurrent workers deadlocked (error 1213). Here a plain read, outside any
//! transaction, finds the exhausted rows and the lowest eligible ids, and
//! every write locks rows by primary key and checks them again. A claim skips
//! the rows others hold and, holding some, waits for none; the dead-letter
//! statement waits for them in id order. No cycle of claims, acknowledgements
//! and failures can form. Nothing depends on the isolation level or the binary
//! log format.
//!
//! A process of an earlier version still scans with locks, so the caller
//! keeps retrying deadlocks.

use super::ClaimedOutboxEvent;
use super::claim::{Claim, DEAD_LETTER_REASON};
use crate::db::Transaction;
use crate::{Error, Orm, RullstPool};

/// Exhausted ids of one status read at once. Reading a long backlog in few
/// lists matters: each read passes the index entries of all rows moved so
/// far, until InnoDB purges them.
const EXHAUSTED_LIST: usize = 20_000;

/// Exhausted rows dead-lettered by one statement.
const SWEEP: usize = 500;

/// The placeholders of that statement for a short list.
const SHORT_SWEEP: usize = 32;

/// Eligible ids of one status read for each round. A round finds none it can
/// lock only when other workers took or hold all of them; the next one then
/// reads more.
const WINDOWS: [usize; 6] = [32, 128, 512, 512, 512, 512];

/// Rows [`survey_sql`] found.
#[derive(Debug, Default, PartialEq, Eq)]
struct Survey {
    exhausted: Vec<i64>,
    /// The lowest eligible ids: pending and lease-expired rows.
    eligible: Vec<i64>,
    /// Whether a status had at least `window` eligible rows.
    more: bool,
}

const EXHAUSTED: i64 = 0;
const PENDING: i64 = 1;
const EXPIRED: i64 = 2;

impl Survey {
    fn of(rows: Vec<(i64, i64)>, window: usize) -> Self {
        let mut survey = Self::default();
        let (mut pending, mut expired) = (0, 0);
        for (kind, id) in rows {
            match kind {
                EXHAUSTED => survey.exhausted.push(id),
                PENDING => {
                    pending += 1;
                    survey.eligible.push(id);
                }
                _ => {
                    expired += 1;
                    survey.eligible.push(id);
                }
            }
        }
        survey.more = pending >= window || expired >= window;
        survey
    }
}

/// `count` ids for a statement with that many placeholders: the text stays
/// one of a few, so the connection's statement cache keeps working. `ids` is
/// not empty; its last id fills the rest.
fn padded(ids: &[i64], count: usize) -> impl Iterator<Item = i64> + '_ {
    (0..count).filter_map(|index| ids.get(index).or(ids.last()).copied())
}

fn placeholders(count: usize) -> String {
    vec!["?"; count].join(", ")
}

/// One plain read of the exhausted rows (their `attempts` index) and of the
/// lowest eligible ids of each status. `sql.rs` explains the status range.
/// MySQL cannot estimate the rows of an index range bound to a statement
/// parameter, so it still prefers the primary key; the optimizer hint names
/// the claim index. MySQL ignores a hint whose index does not exist (with a
/// warning), and MariaDB ignores the hint syntax.
fn survey_sql(window: usize) -> String {
    let claim_index = "/*+ INDEX(rullst_outbox rullst_outbox_claim_idx) */";
    format!(
        "(SELECT {EXHAUSTED} AS kind, id FROM rullst_outbox WHERE stream = ? AND status = 'pending' AND attempts >= ? LIMIT {EXHAUSTED_LIST}) \
         UNION ALL (SELECT {EXHAUSTED}, id FROM rullst_outbox WHERE stream = ? AND status = 'processing' AND attempts >= ? AND claim_expires_at_epoch <= ? LIMIT {EXHAUSTED_LIST}) \
         UNION ALL (SELECT {claim_index} {PENDING}, id FROM rullst_outbox WHERE stream = ? AND status >= 'pending' AND status <= 'pending' AND available_at_epoch <= ? AND attempts < ? ORDER BY status, id LIMIT {window}) \
         UNION ALL (SELECT {claim_index} {EXPIRED}, id FROM rullst_outbox WHERE stream = ? AND status >= 'processing' AND status <= 'processing' AND claim_expires_at_epoch <= ? AND attempts < ? ORDER BY status, id LIMIT {window})"
    )
}

/// `FORCE INDEX (PRIMARY)` keeps the locks on the listed rows.
fn dead_letter_sql(count: usize) -> String {
    format!(
        "UPDATE rullst_outbox FORCE INDEX (PRIMARY) SET status = 'dead_letter', claimed_by = '', claim_key = '', claim_expires_at_epoch = 0, last_error = ? \
         WHERE id IN ({}) AND stream = ? AND attempts >= ? AND (status = 'pending' OR (status = 'processing' AND claim_expires_at_epoch <= ?))",
        placeholders(count)
    )
}

fn lock_sql(window: usize) -> String {
    format!(
        "SELECT id FROM rullst_outbox FORCE INDEX (PRIMARY) WHERE id IN ({}) AND stream = ? AND attempts < ? \
         AND ((status = 'pending' AND available_at_epoch <= ?) OR (status = 'processing' AND claim_expires_at_epoch <= ?)) \
         ORDER BY id LIMIT 1 FOR UPDATE SKIP LOCKED",
        placeholders(2 * window)
    )
}

// The all-features build that mutation testing uses selects the PostgreSQL
// driver, so only the MySQL and MariaDB matrix tests run these methods.
#[cfg_attr(test, mutants::skip)]
impl Claim<'_> {
    /// One claim. The outer error is one of the pool, as in
    /// [`super::claim::retry_deadlocks`].
    pub(super) async fn attempt_mysql(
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

#[cfg(test)]
#[path = "claim_mysql_tests.rs"]
mod tests;
