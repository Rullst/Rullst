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
    /// `finish` uses to move the clock's high-water mark; `None` for one that
    /// holds the write lock from its start.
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
    /// clock and capacities as [`begin`](Self::begin) does; `finish` moves the
    /// clock's high-water mark when the operation ends in a later second.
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

    pub async fn finish(mut self) -> Result<(), Error> {
        self.now = self.check_time()?;
        let clock = self.clock;
        let minimum = self.now;
        let deadline = self.deadline;
        match self.read_from {
            None => self.commit_write().await?,
            Some(pool) => self.end_read(pool).await?,
        }
        let now = clock
            .now()
            .and_then(checked_time)
            .map_err(|_| Error::UncertainCommit)?;
        if now < minimum || deadline.is_some_and(|limit| now >= limit) {
            return Err(Error::UncertainCommit);
        }
        Ok(())
    }

    /// Records the operation's time and revision, checks the time again and
    /// commits.
    async fn commit_write(mut self) -> Result<(), Error> {
        let result = sqlx::query("UPDATE rullst_supervision_meta SET last_now=?,revision=? WHERE id=1 AND last_now=? AND revision=?")
            .bind(self.now).bind(self.revision).bind(self.previous_time).bind(self.initial_revision)
            .execute(&mut *self.tx).await.map_err(storage)?;
        if result.rows_affected() != 1 {
            return Err(Error::Configuration);
        }
        self.check_time()?;
        self.tx.commit().await.map_err(|_| Error::UncertainCommit)
    }

    /// Ends a read's snapshot, which wrote nothing. When the operation ended
    /// in a later second than the stored high-water mark, a transaction of
    /// its own then moves the mark there (unless another operation already
    /// moved it as far), so a later operation whose clock reads an earlier
    /// second still fails with [`Error::Clock`]; within one second a read
    /// takes no lock at all. The time is checked again before that commit,
    /// as a write checks it before its own.
    async fn end_read(self, pool: &SqlitePool) -> Result<(), Error> {
        let Self {
            tx,
            now,
            previous_time,
            deadline,
            clock,
            ..
        } = self;
        // The snapshot is released first: with four pooled connections,
        // holding it while waiting for a second one could exhaust the pool.
        tx.commit().await.map_err(storage)?;
        let mark = if now > previous_time {
            let mut tx = pool.begin_with("BEGIN IMMEDIATE").await.map_err(storage)?;
            sqlx::query("UPDATE rullst_supervision_meta SET last_now=? WHERE id=1 AND last_now<?")
                .bind(now)
                .bind(now)
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
            Some(tx)
        } else {
            None
        };
        current_time(clock, now, deadline)?;
        if let Some(tx) = mark {
            tx.commit().await.map_err(|_| Error::UncertainCommit)?;
        }
        Ok(())
    }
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
