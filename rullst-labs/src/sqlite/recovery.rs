use super::{
    exercises::bounded,
    record::{JobState, JobView},
    store::{SqliteLabs, storage},
    transaction::Operation,
};
use crate::{
    AttemptBinding, Clock, ExecutionFailure, ExecutionProfile, LabError as Error, Reference, Scope,
    SignedReceipt, Teardown, WorkerOutcome,
};

/// A fenced attempt whose teardown the controller must confirm.
/// `#[non_exhaustive]`: returned by the store, never built by callers.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct CleanupJob {
    pub scope: Scope,
    pub id: Reference,
    pub binding: AttemptBinding,
    pub lease_until: i64,
}
impl<C: Clock> SqliteLabs<C> {
    /// Fences a controller-owned failed attempt immediately, before teardown.
    /// An old nonce cannot fence a newer attempt. This is a dedicated job-plane
    /// operation and must never be exposed as a student capability.
    pub async fn abandon_attempt(&self, job: &super::LeasedJob) -> Result<CleanupJob, Error> {
        bounded(async {
            let mut tx = Operation::begin(self, None).await?;
            let (mut record, content) = self.load_job(&mut tx, job.scope(), job.id()).await?;
            if record.binding()? != *job.input().binding() {
                return Err(Error::Conflict);
            }
            let revision = record.view.revision;
            if record.view.state == JobState::Running {
                record.view.state = if record.view.expires_at <= tx.now {
                    JobState::Expired
                } else {
                    JobState::Uncertain
                };
                record.next(tx.now)?;
                self.save_job(&mut tx, &record, content.as_deref(), revision)
                    .await?;
            }
            let lease = record.lease.as_ref().ok_or(Error::Integrity)?;
            let cleanup = CleanupJob {
                scope: job.scope().clone(),
                id: job.id().clone(),
                binding: record.binding()?,
                lease_until: lease.until,
            };
            tx.commit().await?;
            Ok(cleanup)
        })
        .await
    }
    /// Dedicated controller only. Fences expired leases before asking the runner
    /// to kill/reap its owned cgroup and remove the disposable workspace. Finding
    /// an item here does not prove cleanup and never itself permits a retry.
    ///
    /// Jobs this call fences come first, then the earliest lease end (since
    /// 13.1), so jobs whose teardown stays unconfirmed cannot keep a later
    /// one `Running`. When more than `limit` jobs may wait, do not continue
    /// from this call's jobs: walk every page with
    /// [`cleanup_candidates_after`](Self::cleanup_candidates_after), starting
    /// with `None`. That call has another order, so a job returned here is not
    /// a cursor for it and would skip jobs.
    pub async fn cleanup_candidates(&self, limit: u32) -> Result<Vec<CleanupJob>, Error> {
        self.cleanup_page("SELECT substr(tenant,1,97),substr(course,1,97),substr(id,1,97) FROM labs_jobs WHERE lease_until>0 AND (state<>'Running' OR lease_until<=?1 OR expires_at<=?1) AND (lease_until,tenant,course,id)>(?3,?4,?5,?6) ORDER BY state<>'Running',lease_until,tenant,course,id LIMIT ?2", None, limit).await
    }
    /// [`cleanup_candidates`](Self::cleanup_candidates) in pages (13.1): the
    /// next `limit` jobs after `after`, the last job of the previous page of
    /// this method, or the first page for `None`. The order is the lease end, then the scope
    /// and ID, whatever the job's state, so a walk until an empty page reaches
    /// every job that was waiting when it began, also while others are
    /// reconciled. Start each periodic walk with `None`.
    pub async fn cleanup_candidates_after(
        &self,
        after: Option<&CleanupJob>,
        limit: u32,
    ) -> Result<Vec<CleanupJob>, Error> {
        self.cleanup_page("SELECT substr(tenant,1,97),substr(course,1,97),substr(id,1,97) FROM labs_jobs WHERE lease_until>0 AND (state<>'Running' OR lease_until<=?1 OR expires_at<=?1) AND (lease_until,tenant,course,id)>(?3,?4,?5,?6) ORDER BY lease_until,tenant,course,id LIMIT ?2", after, limit).await
    }
    /// One page of `query`, whose parameters are the time, the limit and the
    /// key of `after`; without it, the key before every job's.
    async fn cleanup_page(
        &self,
        query: &'static str,
        after: Option<&CleanupJob>,
        limit: u32,
    ) -> Result<Vec<CleanupJob>, Error> {
        if !(1..=32).contains(&limit) {
            return Err(Error::InvalidInput);
        }
        let (lease, tenant, course, id) = after.map_or((0, "", "", ""), |job| {
            (
                job.lease_until,
                job.scope.tenant.as_str(),
                job.scope.course.as_str(),
                job.id.as_str(),
            )
        });
        bounded(async {
            let mut tx = Operation::begin(self, None).await?;
            let keys: Vec<(String, String, String)> = sqlx::query_as(query)
                .bind(tx.now)
                .bind(limit)
                .bind(lease)
                .bind(tenant)
                .bind(course)
                .bind(id)
                .fetch_all(&mut *tx.tx)
                .await
                .map_err(storage)?;
            let mut jobs = Vec::with_capacity(keys.len());
            for (tenant, course, id) in keys {
                let scope = Scope::new(tenant, course).map_err(|_| Error::Integrity)?;
                let id = Reference::new(id).map_err(|_| Error::Integrity)?;
                let (mut record, content) = self.load_job(&mut tx, &scope, &id).await?;
                let revision = record.view.revision;
                if record.view.state == JobState::Running {
                    record.view.state = if record.view.expires_at <= tx.now {
                        JobState::Expired
                    } else {
                        JobState::Uncertain
                    };
                    record.next(tx.now)?;
                    self.save_job(&mut tx, &record, content.as_deref(), revision)
                        .await?;
                }
                let lease = record.lease.as_ref().ok_or(Error::Integrity)?;
                jobs.push(CleanupJob {
                    scope,
                    id,
                    binding: record.binding()?,
                    lease_until: lease.until,
                });
            }
            tx.commit().await?;
            Ok(jobs)
        })
        .await
    }
    /// Only a controller-signed worker-loss receipt with confirmed teardown may
    /// reconcile a real abandoned attempt. It never awards a grade. Retrying a
    /// pure function is explicit, capped at two attempts and requires a new nonce.
    /// The receipt is a cleanup attestation: sign `Rejected(WorkerLost)` for the
    /// abandoned attempt's binding whatever the attempt did before teardown.
    pub async fn reconcile_cleanup(
        &self,
        scope: &Scope,
        id: &Reference,
        signed: &SignedReceipt,
        retry: bool,
    ) -> Result<JobView, Error> {
        let ExecutionProfile::PinnedRunner { receipt_key, .. } = &self.config.profile else {
            return Err(Error::Unsupported);
        };
        signed.verify(receipt_key)?;
        if signed.receipt.teardown != Teardown::Confirmed
            || signed.receipt.output.outcome
                != WorkerOutcome::Rejected(ExecutionFailure::WorkerLost)
        {
            return Err(Error::Uncertain);
        }
        self.finish_cleanup(scope, id, &signed.receipt.output.binding, retry)
            .await
    }
    pub async fn reconcile_simulation_cleanup(
        &self,
        job: &CleanupJob,
        retry: bool,
    ) -> Result<JobView, Error> {
        if self.config.profile != ExecutionProfile::Simulation {
            return Err(Error::Unsupported);
        }
        self.finish_cleanup(&job.scope, &job.id, &job.binding, retry)
            .await
    }
    async fn finish_cleanup(
        &self,
        scope: &Scope,
        id: &Reference,
        binding: &AttemptBinding,
        retry: bool,
    ) -> Result<JobView, Error> {
        bounded(async {
            let mut tx = Operation::begin(self, None).await?;
            let (mut record, mut content) = self.load_job(&mut tx, scope, id).await?;
            if !matches!(
                record.view.state,
                JobState::Cancelled | JobState::Expired | JobState::Uncertain
            ) || record.binding()? != *binding
            {
                return Err(Error::Conflict);
            }
            let (exercise, enabled) = self
                .load_exercise(
                    &mut tx,
                    scope,
                    &record.view.exercise.id,
                    &record.view.exercise.revision,
                )
                .await?;
            let revision = record.view.revision;
            if record.view.state == JobState::Uncertain {
                record.view.state = if record.view.expires_at.saturating_sub(tx.now)
                    <= i64::from(exercise.limits().wall_seconds()) + self.config.claim_margin()
                {
                    JobState::Expired
                } else if retry && enabled && record.attempts < 2 {
                    JobState::Queued
                } else {
                    JobState::Cancelled
                };
            }
            if record.view.state != JobState::Queued {
                content = None;
            }
            record.lease = None;
            record.next(tx.now)?;
            self.save_job(&mut tx, &record, content.as_deref(), revision)
                .await?;
            tx.commit().await?;
            self.public_view(record.view)
        })
        .await
    }
}
