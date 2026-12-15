//! # Rullst Queue System (`rullst::queue`)
//!
//! Provides a unified API for dispatching and processing background jobs.
//!
//! ## Drivers
//! - **SQLite** (`queue-sqlite`, opt-in): Uses an auto-created `rullst_jobs`
//!   table.
//! - **Redis** (optional): Requires the `queue-redis` feature flag.
//!
//! ## Quick Start
//! ```rust,no_run
//! use rullst_core::queue::{Queue, QueueError, Worker, WorkerHandle};
//!
//! async fn configure_worker(queue: &Queue) -> Result<WorkerHandle, QueueError> {
//!     queue
//!         .dispatch("send_email", serde_json::json!({"to": "user@example.com"}))
//!         .await?;
//!
//!     let mut worker = Worker::new(queue);
//!     worker.register("send_email", |payload| async move {
//!         println!("Sending email to: {}", payload["to"]);
//!         Ok(())
//!     });
//!     worker.run()
//! }
//! ```

#[cfg(feature = "queue-redis")]
/// Redis queue driver implementation.
pub mod redis;
#[cfg(feature = "queue-sqlite")]
/// SQLite queue driver implementation.
pub mod sqlite;
/// Background job worker executor.
pub mod worker;

mod activity;
mod bounds;
mod deferral;
mod error;
mod preview;
pub(crate) use activity::{QueueActivity, QueueActivitySnapshot};
#[cfg(any(feature = "queue-sqlite", feature = "queue-redis"))]
pub(crate) use bounds::unix_timestamp_millis_ceil;
#[cfg(feature = "queue-sqlite")]
pub(crate) use bounds::unix_timestamp_millis_floor;
#[cfg(any(feature = "queue-sqlite", feature = "queue-redis"))]
use bounds::validate_max_stalled_leases;

#[cfg(test)]
mod defaults_tests;
#[cfg(test)]
mod lease_tests;
#[cfg(all(test, feature = "queue-sqlite", not(miri)))]
mod recovery_tests;
#[cfg(all(test, feature = "queue-sqlite", not(miri)))]
mod sqlite_claim_commit_tests;
#[cfg(all(test, feature = "queue-sqlite", not(miri)))]
mod sqlite_claim_tests;
#[cfg(test)]
mod test_support;
#[cfg(all(test, feature = "queue-sqlite"))]
mod tests;
#[cfg(test)]
mod worker_activity_tests;
#[cfg(test)]
mod worker_lifecycle_tests;
#[cfg(test)]
mod worker_tests;

pub use deferral::{
    CarbonAwarePlanner, CarbonIntensitySource, DEFAULT_SOURCE_TIMEOUT, Deferral, DeferralError,
    DeferralPlan, DeferralReason, DeferredJob, FixedIntensitySource, IntensityForecast,
    IntensitySlot, IntensitySourceError, MAX_DEFERRAL_WINDOWS, ScheduleDeferral, TimeWindow,
};
pub use error::QueueError;
pub use preview::QueuedJobPreview;
#[cfg(feature = "queue-redis")]
pub use redis::redis_driver::RedisDriver;
#[cfg(feature = "queue-sqlite")]
pub use sqlite::SqliteDriver;
pub use worker::{JobHandler, Worker, WorkerHandle};

use async_trait::async_trait;
use serde_json::Value;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use uuid::Uuid;

const MAX_SCHEDULE_DELAY: Duration = Duration::from_secs(366 * 24 * 60 * 60);

/// Stalled leases after which the built-in drivers fail a job instead of
/// requeuing it, so a job that keeps killing its worker cannot loop forever.
///
/// Configure it with `SqliteDriver::try_with_max_stalled_leases` or
/// `RedisDriver::try_with_max_stalled_leases`. Added in v13.
pub const DEFAULT_MAX_STALLED_LEASES: u32 = 5;
/// Largest value accepted by the drivers' `try_with_max_stalled_leases`.
/// Added in v13.
pub const MAX_STALLED_LEASES_LIMIT: u32 = 1_000;

// ─── Queued Job ─────────────────────────────────────────────────────────────

/// A job that has been placed on the queue and is ready for processing.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct QueuedJob {
    /// Unique identifier for this job instance.
    pub id: String,
    /// The job type name (used to look up the handler).
    pub name: String,
    /// The JSON payload associated with this job.
    pub payload: Value,
    /// Number of times this job has been attempted.
    pub attempts: u32,
}

/// Detailed job information, used for dashboard monitoring
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[non_exhaustive]
pub struct QueuedJobDetail {
    /// Unique identifier of the queued job.
    pub id: String,
    /// The name/type of the job.
    pub name: String,
    /// The JSON payload of the job as a string.
    pub payload: String,
    /// Current execution status of the job (e.g. "pending", "processing", "failed").
    pub status: String,
    /// Error message if the job failed.
    pub error: Option<String>,
    /// Number of processing attempts made so far.
    pub attempts: i32,
    /// Time when the job was originally created/pushed.
    pub created_at: String,
    /// Time when the job status was last updated.
    pub updated_at: String,
}

impl QueuedJob {
    /// A job as a custom [`QueueDriver`] returns it from `pop`. The struct is
    /// `#[non_exhaustive]` since 13.0.0-alpha.6, so drivers outside this crate
    /// build it here.
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        payload: Value,
        attempts: u32,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            payload,
            attempts,
        }
    }
}

impl QueuedJobDetail {
    /// A job as a custom [`QueueDriver`] lists it, without an error; add one
    /// with [`QueuedJobDetail::with_error`]. The struct is `#[non_exhaustive]`
    /// since 13.0.0-alpha.6, so drivers outside this crate build it here.
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        payload: impl Into<String>,
        status: impl Into<String>,
        attempts: i32,
        created_at: impl Into<String>,
        updated_at: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            payload: payload.into(),
            status: status.into(),
            error: None,
            attempts,
            created_at: created_at.into(),
            updated_at: updated_at.into(),
        }
    }

    /// The same job with the error message of its last failed attempt.
    pub fn with_error(mut self, error: impl Into<String>) -> Self {
        self.error = Some(error.into());
        self
    }
}

// ─── Queue Driver Trait ─────────────────────────────────────────────────────

/// Abstraction over queue storage backends.
///
/// Implement this trait to add support for new queue backends.
/// The framework ships with `SqliteDriver` and (optionally) `RedisDriver`.
#[async_trait]
pub trait QueueDriver: Send + Sync {
    /// Push a new job onto the queue.
    async fn push(&self, id: &str, job_name: &str, payload: &str) -> Result<(), QueueError>;
    /// Push a job that must not be claimed before `available_at`.
    ///
    /// Custom drivers remain source-compatible. Their default implementation accepts jobs that
    /// are already due and fails closed for future delivery until the backend implements durable
    /// scheduling.
    async fn push_at(
        &self,
        id: &str,
        job_name: &str,
        payload: &str,
        available_at: SystemTime,
    ) -> Result<(), QueueError> {
        if available_at > SystemTime::now() {
            Err(QueueError::Unsupported(
                "this driver cannot persist future scheduled jobs".to_string(),
            ))
        } else {
            self.push(id, job_name, payload).await
        }
    }
    /// Pop the next available job from the queue (FIFO).
    ///
    /// [`Worker`] always drives this future to completion and never cancels an
    /// in-flight claim, so implementations may commit the claim before they
    /// return. Graceful worker shutdown waits for that call, so it should not
    /// block indefinitely.
    async fn pop(&self) -> Result<Option<QueuedJob>, QueueError>;
    /// Claims like [`Self::pop`] and records that this claim counts as
    /// stalled only once `lease` has passed.
    ///
    /// Stalled-lease recovery is queue-wide, so without a recorded lease a
    /// worker with a short `stalled_after` would requeue another worker's
    /// longer-running job. The SQLite and Redis drivers store the deadline
    /// with the claim and [`Self::recover_stalled`] honours it whatever age
    /// the recovering worker passes. The default ignores `lease` and calls
    /// `pop`. Added in v13.
    async fn pop_with_lease(
        &self,
        lease: std::time::Duration,
    ) -> Result<Option<QueuedJob>, QueueError> {
        let _ = lease;
        self.pop().await
    }
    /// Mark a job as successfully completed.
    ///
    /// Drivers may remove it immediately or retain a bounded history under an explicit policy.
    /// This transition is not fenced by claim; [`Worker`] uses
    /// [`Self::mark_complete_attempt`].
    async fn mark_complete(&self, job_id: &str) -> Result<(), QueueError>;
    /// Mark a job as failed, recording the error message.
    async fn mark_failed(&self, job_id: &str, error: &str) -> Result<(), QueueError>;
    /// Return an interrupted processing job to the pending state.
    async fn requeue(&self, _job_id: &str, _reason: &str) -> Result<(), QueueError> {
        Err(QueueError::Unsupported(
            "this driver cannot requeue interrupted jobs".to_string(),
        ))
    }
    /// Marks the exact claim returned by [`Self::pop`] as completed.
    ///
    /// `attempt` is that claim's [`QueuedJob::attempts`] value and acts as a
    /// fencing token: the built-in drivers complete the job only while it is
    /// still processing under the same attempt, so a worker whose lease was
    /// recovered and claimed again cannot finish the newer claim. [`Worker`]
    /// calls this method. The default delegates to [`Self::mark_complete`]
    /// without a fence, so existing custom drivers keep their behaviour.
    async fn mark_complete_attempt(&self, job_id: &str, _attempt: u32) -> Result<(), QueueError> {
        self.mark_complete(job_id).await
    }
    /// Marks the exact claim returned by [`Self::pop`] as failed.
    ///
    /// Fenced like [`Self::mark_complete_attempt`]; the default delegates to
    /// [`Self::mark_failed`].
    async fn mark_failed_attempt(
        &self,
        job_id: &str,
        _attempt: u32,
        error: &str,
    ) -> Result<(), QueueError> {
        self.mark_failed(job_id, error).await
    }
    /// Returns the exact claim returned by [`Self::pop`] to the pending state.
    ///
    /// Fenced like [`Self::mark_complete_attempt`]; the default delegates to
    /// [`Self::requeue`].
    async fn requeue_attempt(
        &self,
        job_id: &str,
        _attempt: u32,
        reason: &str,
    ) -> Result<(), QueueError> {
        self.requeue(job_id, reason).await
    }
    /// Returns the exact claim returned by [`Self::pop`] to the pending state,
    /// not claimable again until `delay` has passed.
    ///
    /// [`Worker`] uses this to hand back a job whose name it has no handler
    /// for, so a worker that registered that name (for example a newer version
    /// during a rolling deploy) can run it. Fenced like
    /// [`Self::mark_complete_attempt`]. The default returns
    /// [`QueueError::Unsupported`], and the worker then fails the job instead.
    async fn requeue_attempt_after(
        &self,
        _job_id: &str,
        _attempt: u32,
        _reason: &str,
        _delay: Duration,
    ) -> Result<(), QueueError> {
        Err(QueueError::Unsupported(
            "this driver cannot defer claimed jobs".to_string(),
        ))
    }
    /// Recover processing leases left behind by a crashed worker.
    ///
    /// A claim made with [`Self::pop_with_lease`] is stalled once its own
    /// lease has passed; any other claim once it is older than `stale_after`.
    ///
    /// The built-in SQLite and Redis drivers fail a job, instead of returning
    /// it to pending, when its lease has stalled [`DEFAULT_MAX_STALLED_LEASES`]
    /// times (configurable per driver), and report both requeued and failed
    /// leases in the returned count.
    async fn recover_stalled(&self, _stale_after: std::time::Duration) -> Result<u64, QueueError> {
        Err(QueueError::Unsupported(
            "this driver cannot recover stalled jobs".to_string(),
        ))
    }
    /// Return the count of pending jobs.
    async fn pending_count(&self) -> Result<u64, QueueError>;
    /// List all recent jobs for monitoring
    async fn list_all_jobs(&self, _limit: u32) -> Result<Vec<QueuedJobDetail>, QueueError> {
        Err(QueueError::Unsupported(
            "this queue driver does not expose job inspection".to_string(),
        ))
    }
    /// Lists the records [`Self::list_all_jobs`] would, with each payload and
    /// error cut to at most `max_field_bytes` bytes (see [`QueuedJobPreview`]).
    ///
    /// The SQLite and Redis drivers cut the values in SQL and Lua, so complete
    /// payloads and errors never leave the store. The default projects
    /// [`Self::list_all_jobs`] and still loads complete records first.
    /// Added in v13.
    async fn list_job_previews(
        &self,
        limit: u32,
        max_field_bytes: u32,
    ) -> Result<Vec<QueuedJobPreview>, QueueError> {
        Ok(self
            .list_all_jobs(limit)
            .await?
            .into_iter()
            .map(|detail| QueuedJobPreview::from_detail(detail, max_field_bytes))
            .collect())
    }
    /// Retry a failed job
    async fn retry_failed_job(&self, _job_id: &str) -> Result<(), QueueError> {
        Err(QueueError::Unsupported(
            "this queue driver does not expose failed-job retry".to_string(),
        ))
    }
    /// Legacy, misnamed hook that purges failed jobs in the SQLite driver.
    async fn purge_completed_jobs(&self) -> Result<(), QueueError> {
        Err(QueueError::Unsupported(
            "this queue driver does not expose failed-job purge".to_string(),
        ))
    }
    /// Purge failed jobs retained by the backend.
    async fn purge_failed_jobs(&self) -> Result<(), QueueError> {
        self.purge_completed_jobs().await
    }
    /// Purge successful jobs retained by an explicit backend history policy.
    async fn purge_completed_history(&self) -> Result<(), QueueError> {
        Err(QueueError::Unsupported(
            "this queue driver does not retain completed job history".to_string(),
        ))
    }
}

// ─── Queue Facade ───────────────────────────────────────────────────────────

/// The main queue facade for dispatching background jobs.
///
/// Provides a driver-agnostic API. Create with `Queue::sqlite()` or `Queue::redis()`.
pub struct Queue {
    driver: Arc<Box<dyn QueueDriver>>,
    activity: Arc<QueueActivity>,
}

impl Queue {
    /// Create a queue backed by SQLite. The `rullst_jobs` table is auto-created.
    #[cfg(feature = "queue-sqlite")]
    pub async fn sqlite(database_url: impl Into<String>) -> Result<Self, QueueError> {
        let driver = SqliteDriver::new(database_url).await?;
        Ok(Self::custom(Box::new(driver)))
    }

    /// Creates a SQLite queue with explicit bounded retention of successful jobs.
    ///
    /// Retained rows include the original payload and are visible to queue inspection. The caller
    /// owns access control and retention policy; [`Self::sqlite`] deletes successes by default.
    #[cfg(feature = "queue-sqlite")]
    pub async fn sqlite_with_completed_history(
        database_url: impl Into<String>,
        retained_jobs: usize,
    ) -> Result<Self, QueueError> {
        let driver = SqliteDriver::new(database_url)
            .await?
            .try_with_completed_history_limit(retained_jobs)?;
        Ok(Self::custom(Box::new(driver)))
    }

    /// Create a queue backed by Redis. Requires the `queue-redis` feature.
    #[cfg(feature = "queue-redis")]
    #[cfg_attr(mutants, mutants::skip)]
    pub fn redis(redis_url: impl Into<String>) -> Result<Self, QueueError> {
        let driver = redis::redis_driver::RedisDriver::new(redis_url)?;
        Ok(Self::custom(Box::new(driver)))
    }

    /// Create a queue from any custom driver implementing `QueueDriver`.
    pub fn custom(driver: Box<dyn QueueDriver>) -> Self {
        Self {
            driver: Arc::new(driver),
            activity: Arc::default(),
        }
    }

    /// Dispatch a named job with a JSON payload onto the queue.
    ///
    /// # Errors
    /// Returns [`QueueError::InvalidConfiguration`] for an empty job name or
    /// one longer than 256 bytes.
    pub async fn dispatch(&self, job_name: &str, payload: Value) -> Result<String, QueueError> {
        bounds::validate_job_name(job_name)?;
        let id = Uuid::new_v4().to_string();
        let payload_str = serde_json::to_string(&payload)
            .map_err(|e| QueueError::Serialization(e.to_string()))?;
        self.driver.push(&id, job_name, &payload_str).await?;
        Ok(id)
    }

    /// Dispatches a durable job that cannot be claimed before `available_at`.
    ///
    /// The built-in SQLite and Redis drivers support millisecond scheduling for at most 366 days
    /// ahead. Actual execution occurs on the first worker poll after the timestamp; wall-clock
    /// precision, provider acceptance, and exactly-once delivery are not implied. Job names are
    /// validated as in [`Self::dispatch`].
    pub async fn dispatch_at(
        &self,
        job_name: &str,
        payload: Value,
        available_at: SystemTime,
    ) -> Result<String, QueueError> {
        bounds::validate_job_name(job_name)?;
        if available_at.duration_since(UNIX_EPOCH).is_err() {
            return Err(QueueError::InvalidConfiguration(
                "scheduled timestamp predates the Unix epoch".to_string(),
            ));
        }
        let now = SystemTime::now();
        if available_at
            .duration_since(now)
            .is_ok_and(|delay| delay > MAX_SCHEDULE_DELAY)
        {
            return Err(QueueError::InvalidConfiguration(
                "scheduled jobs may be dispatched at most 366 days ahead".to_string(),
            ));
        }
        let id = Uuid::new_v4().to_string();
        let payload_str = serde_json::to_string(&payload)
            .map_err(|error| QueueError::Serialization(error.to_string()))?;
        self.driver
            .push_at(&id, job_name, &payload_str, available_at)
            .await?;
        Ok(id)
    }

    /// Return the number of pending jobs in the queue.
    pub async fn pending_count(&self) -> Result<u64, QueueError> {
        self.driver.pending_count().await
    }

    /// List all recent jobs for visual monitoring
    pub async fn list_all_jobs(&self, limit: u32) -> Result<Vec<QueuedJobDetail>, QueueError> {
        self.driver.list_all_jobs(limit).await
    }

    /// Lists recent jobs with each payload and error cut to at most
    /// `max_field_bytes` bytes; see [`QueueDriver::list_job_previews`].
    /// Added in v13.
    pub async fn list_job_previews(
        &self,
        limit: u32,
        max_field_bytes: u32,
    ) -> Result<Vec<QueuedJobPreview>, QueueError> {
        self.driver.list_job_previews(limit, max_field_bytes).await
    }

    /// Retry a failed job in the queue
    pub async fn retry_failed_job(&self, job_id: &str) -> Result<(), QueueError> {
        self.driver.retry_failed_job(job_id).await?;
        self.activity.retried();
        Ok(())
    }

    /// Purge failed jobs retained by the queue backend.
    pub async fn purge_failed_jobs(&self) -> Result<(), QueueError> {
        self.driver.purge_failed_jobs().await
    }

    /// Purges successful jobs retained by the queue backend.
    pub async fn purge_completed_history(&self) -> Result<(), QueueError> {
        self.driver.purge_completed_history().await
    }

    /// Get an `Arc` reference to the internal driver (for sharing with `Worker`).
    pub(crate) fn driver_ref(&self) -> Arc<Box<dyn QueueDriver>> {
        Arc::clone(&self.driver)
    }

    /// The process-local worker counters shared with every [`Worker`].
    pub(crate) fn activity(&self) -> Arc<QueueActivity> {
        Arc::clone(&self.activity)
    }
}
