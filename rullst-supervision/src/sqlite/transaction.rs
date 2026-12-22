use super::{SqliteSupervision, startup, storage};
use crate::{Clock, Revision, StoreConfig, SupervisionError as Error, clock::checked_time};
use sqlx::{Sqlite, SqlitePool, Transaction};

pub(super) struct Operation<'a, C> {
    pub tx: Transaction<'static, Sqlite>,
    pub now: i64,
    pub config: &'a StoreConfig,
    pub revision: i64,
    initial_revision: i64,
    previous_time: i64,
    deadline: Option<i64>,
    clock: &'a C,
    /// The pool of an operation that only reads ([`Operation::read`]), which
    /// [`finish_read`](Operation::finish_read) may need to move the clock's
    /// high-water mark; `None` for one that holds the write lock from its
    /// start.
    read_from: Option<&'a SqlitePool>,
}

impl<'a, C: Clock> Operation<'a, C> {
    /// An operation that may write: `BEGIN IMMEDIATE` takes the store's one
    /// write lock first, so it serializes with every other writer.
    pub async fn begin(store: &'a SqliteSupervision<C>) -> Result<Self, Error> {
        let before = checked_time(store.clock.now()?)?;
        let tx = store
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        Self::started(store, before, tx).await
    }

    /// An operation that only reads: a deferred transaction reads one
    /// consistent snapshot without the write lock, so reads neither queue
    /// behind each other nor commit anything. It checks the configuration,
    /// clock and capacities as [`begin`](Self::begin) does, and ends with
    /// [`finish_read`](Self::finish_read).
    pub async fn read(store: &'a SqliteSupervision<C>) -> Result<Self, Error> {
        let before = checked_time(store.clock.now()?)?;
        let tx = store.pool.begin().await.map_err(storage)?;
        let mut operation = Self::started(store, before, tx).await?;
        operation.read_from = Some(&store.pool);
        Ok(operation)
    }

    /// [`begin`](Self::begin) for `open`, which retries a step whose wait
    /// runs out (see `establish`).
    pub async fn bootstrap(store: &'a SqliteSupervision<C>) -> Result<Self, Error> {
        let before = checked_time(store.clock.now()?)?;
        let tx = super::establish::retry(|| store.pool.begin_with("BEGIN IMMEDIATE"))
            .await
            .map_err(startup)?;
        Self::started(store, before, tx).await
    }

    async fn started(
        store: &'a SqliteSupervision<C>,
        before: i64,
        mut tx: Transaction<'static, Sqlite>,
    ) -> Result<Self, Error> {
        let rows: Vec<(i64, i64, String, i64, i64)> = sqlx::query_as(
            "SELECT id,version,substr(config,1,1025),last_now,revision FROM rullst_supervision_meta LIMIT 2",
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(storage)?;
        let (previous_time, revision) = match rows.as_slice() {
            [(1, 2, config, time, revision)]
                if config == &store.config_key() && *time >= 0 && *revision >= 0 =>
            {
                (*time, *revision)
            }
            _ => return Err(Error::Configuration),
        };
        let now = checked_time(store.clock.now()?)?;
        if now < before || now < previous_time {
            return Err(Error::Clock);
        }
        let counts: (i64,i64,i64,i64,i64,i64) = sqlx::query_as("SELECT (SELECT COUNT(*) FROM rullst_supervision_grants), (SELECT COUNT(*) FROM rullst_supervision_sessions), (SELECT COUNT(*) FROM rullst_supervision_events), (SELECT COUNT(*) FROM rullst_supervision_managed), (SELECT COUNT(*) FROM rullst_supervision_courses), (SELECT COUNT(*) FROM rullst_supervision_analysis)")
            .fetch_one(&mut *tx).await.map_err(storage)?;
        let limits = &store.config.limits;
        for (count, limit) in [
            (counts.0, limits.grants),
            (counts.1, limits.sessions),
            (counts.2, limits.events),
            (counts.3, limits.managed),
            (counts.4, limits.managed * 64),
            (counts.5, limits.sessions),
        ] {
            if !(0..=limit).contains(&count) {
                return Err(Error::Configuration);
            }
        }
        Ok(Self {
            tx,
            now,
            config: &store.config,
            revision,
            initial_revision: revision,
            previous_time,
            deadline: None,
            clock: &store.clock,
            read_from: None,
        })
    }

    pub fn next_revision(&mut self) -> Result<Revision, Error> {
        self.revision = self
            .revision
            .checked_add(1)
            .ok_or(Error::RevisionExhausted)?;
        Revision::new(self.revision)
    }

    pub fn check_revision(&self, stored: i64) -> Result<Revision, Error> {
        if stored <= 0 || stored > self.revision {
            return Err(Error::Configuration);
        }
        Revision::new(stored).map_err(|_| Error::Configuration)
    }

    pub fn until(&mut self, deadline: i64) -> Result<(), Error> {
        checked_time(deadline).map_err(|_| Error::Configuration)?;
        if deadline <= self.now {
            return Err(Error::Expired);
        }
        self.deadline = Some(self.deadline.map_or(deadline, |old| old.min(deadline)));
        Ok(())
    }

    fn check_time(&self) -> Result<i64, Error> {
        current_time(self.clock, self.now.max(self.previous_time), self.deadline)
    }

    /// Ends an operation that may write: records its time and revision,
    /// checks the time again, commits and confirms the time after the commit.
    pub async fn finish(mut self) -> Result<(), Error> {
        self.now = self.check_time()?;
        let (clock, minimum, deadline) = (self.clock, self.now, self.deadline);
        let result = sqlx::query("UPDATE rullst_supervision_meta SET last_now=?,revision=? WHERE id=1 AND last_now=? AND revision=?")
            .bind(self.now).bind(self.revision).bind(self.previous_time).bind(self.initial_revision)
            .execute(&mut *self.tx).await.map_err(storage)?;
        if result.rows_affected() != 1 {
            return Err(Error::Configuration);
        }
        self.check_time()?;
        self.tx.commit().await.map_err(|_| Error::UncertainCommit)?;
        confirm_time(clock, minimum, deadline)
    }

    /// Ends an operation that only reads, and says whether its snapshot is
    /// still the store's current state when it ends: `false` when it must be
    /// read again.
    ///
    /// Within the stored high-water second the read commits nothing and is
    /// current. When the clock has moved to a later second, the same
    /// transaction records that second, which takes the write lock: SQLite
    /// grants it only while no other connection holds it and nothing was
    /// committed after the snapshot, so a result returned at the new second
    /// never misses a change recorded at an earlier one. Otherwise
    /// (`SQLITE_BUSY`), the snapshot is dropped, the second is recorded in a
    /// transaction of its own, which waits for the writer, and the read is
    /// stale. The time is checked before the commit and after it, as a write
    /// checks it.
    pub async fn finish_read(mut self) -> Result<bool, Error> {
        self.now = self.check_time()?;
        let (clock, now, deadline) = (self.clock, self.now, self.deadline);
        let pool = self.read_from.ok_or(Error::Configuration)?;
        if now > self.previous_time {
            let recorded = sqlx::query(MARK)
                .bind(now)
                .bind(now)
                .execute(&mut *self.tx)
                .await;
            match recorded {
                Ok(_) => {}
                Err(error) if is_busy(&error) => {
                    self.tx.rollback().await.map_err(storage)?;
                    record_mark(pool, clock, now, deadline).await?;
                    return Ok(false);
                }
                Err(error) => return Err(storage(error)),
            }
        }
        current_time(clock, now, deadline)?;
        self.tx.commit().await.map_err(|_| Error::UncertainCommit)?;
        confirm_time(clock, now, deadline)?;
        Ok(true)
    }
}

/// Moves the clock's high-water mark to `now`, unless another operation
/// already moved it as far.
const MARK: &str = "UPDATE rullst_supervision_meta SET last_now=? WHERE id=1 AND last_now<?";

/// Whether `error` is SQLite's `SQLITE_BUSY` (any extended code): another
/// connection holds the write lock, or committed after this snapshot.
fn is_busy(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .and_then(|error| error.code())
        .and_then(|code| code.parse::<i32>().ok())
        .is_some_and(|code| code & 0xff == 5)
}

/// Records `now` as the high-water mark in a transaction of its own, after
/// a read whose snapshot could not record it.
async fn record_mark<C: Clock>(
    pool: &SqlitePool,
    clock: &C,
    now: i64,
    deadline: Option<i64>,
) -> Result<(), Error> {
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await.map_err(storage)?;
    sqlx::query(MARK)
        .bind(now)
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
    current_time(clock, now, deadline)?;
    tx.commit().await.map_err(|_| Error::UncertainCommit)
}

/// After a commit, whether the clock still reads at least `minimum` and
/// before `deadline`; otherwise the commit's outcome is uncertain.
fn confirm_time<C: Clock>(clock: &C, minimum: i64, deadline: Option<i64>) -> Result<(), Error> {
    let now = clock
        .now()
        .and_then(checked_time)
        .map_err(|_| Error::UncertainCommit)?;
    if now < minimum || deadline.is_some_and(|limit| now >= limit) {
        return Err(Error::UncertainCommit);
    }
    Ok(())
}

/// The clock's time when it reads at least `earliest` and before `deadline`:
/// [`Error::Clock`] when it went back, [`Error::Expired`] once the deadline is
/// reached.
fn current_time<C: Clock>(clock: &C, earliest: i64, deadline: Option<i64>) -> Result<i64, Error> {
    let now = checked_time(clock.now()?)?;
    if now < earliest {
        return Err(Error::Clock);
    }
    if deadline.is_some_and(|deadline| now >= deadline) {
        return Err(Error::Expired);
    }
    Ok(now)
}
