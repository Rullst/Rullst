use super::{
    record::{Asset, Kind, Lifecycle, OperationFailure, Record, tombstone_digest},
    service::MediaService,
    transaction::Operation,
    workflow::Lease,
};
use crate::{
    Action, Authorization, Clock, MediaError as Error, Metadata, Processing, Reference, Scope,
    VideoProvider,
};

impl<P: VideoProvider, C: Clock> MediaService<P, C> {
    /// Records a non-transient outcome under the same fence as `finish` and
    /// releases the lease. The intent stays pending but is never re-executed
    /// until the host explicitly retries or discards it.
    pub(super) async fn stop_intent(
        &self,
        lease: Lease,
        reason: OperationFailure,
        permission_until: Option<i64>,
    ) -> Result<(), Error> {
        let mut tx = Operation::begin(&self.store).await?;
        tx.until(permission_until)?;
        let previous = &lease.record.asset;
        let mut record = tx.get(&previous.scope, &previous.id).await?;
        let revision = record.asset.revision;
        let pending = record.pending.as_mut().ok_or(Error::Conflict)?;
        tx.until(Some(pending.until))?;
        // The same fence as `finish`: the nonce also fixes the pending revision.
        if revision != previous.revision || pending.nonce.as_deref() != Some(&lease.nonce) {
            return Err(Error::Conflict);
        }
        pending.nonce = None;
        pending.until = 0;
        if pending.kind == Kind::Create && reason == OperationFailure::Rejected {
            // The refusal was definitive, so an explicit retry may send again.
            pending.dispatched = false;
        }
        record.asset.failure = Some(reason);
        record.next(tx.now)?;
        tx.save(&record, previous.revision).await?;
        tx.commit().await
    }

    /// Returns a first create that never reached the provider to its state
    /// before `claim`, under the same fence as `finish`: the next management
    /// call sends it, without waiting for the lease of a request that does
    /// not exist. Never for a create that an earlier attempt may have sent.
    pub(super) async fn release_unsent(&self, lease: Lease) -> Result<(), Error> {
        let mut tx = Operation::begin(&self.store).await?;
        let previous = &lease.record.asset;
        let mut record = tx.get(&previous.scope, &previous.id).await?;
        let revision = record.asset.revision;
        let pending = record.pending.as_mut().ok_or(Error::Conflict)?;
        tx.until(Some(pending.until))?;
        if revision != previous.revision || pending.nonce.as_deref() != Some(&lease.nonce) {
            return Err(Error::Conflict);
        }
        pending.nonce = None;
        pending.until = 0;
        pending.dispatched = false;
        record.next(tx.now)?;
        tx.save(&record, previous.revision).await?;
        tx.commit().await
    }

    /// Explicitly resumes a create or metadata update stopped with
    /// `Asset::failure`. A refused creation sends a new create request; an
    /// unconfirmed creation only repeats the persisted marker search and never
    /// sends another create request, unless the provider's create is
    /// idempotent (`VideoProvider::create_is_idempotent`, the S3 adapter).
    pub async fn retry_failed<A: Authorization>(
        &self,
        auth: &A,
        actor: &Reference,
        scope: &Scope,
        id: &Reference,
        expected_revision: i64,
    ) -> Result<Asset, Error> {
        self.bounded(async {
            let permit = self.permit(auth, actor, scope, Action::Manage).await?;
            let mut tx = Operation::begin(&self.store).await?;
            tx.until(Some(permit.expires_at()))?;
            let mut record = stopped(tx.get(scope, id).await?, expected_revision)?.0;
            record.asset.failure = None;
            record.next(tx.now)?;
            tx.save(&record, expected_revision).await?;
            tx.commit().await?;
            self.drive(auth, actor, scope, id).await
        })
        .await
    }

    /// Abandons a stopped intent without contacting the provider.
    ///
    /// A stopped creation becomes a local tombstone: retire its creation ID.
    /// If a remote video carrying its marker exists or appears later, this
    /// store neither owns nor deletes it. A stopped metadata update keeps the
    /// requested local metadata while the remote may still hold earlier
    /// values; a missing remote video is recorded as missing and unpublished.
    pub async fn discard_failed<A: Authorization>(
        &self,
        auth: &A,
        actor: &Reference,
        scope: &Scope,
        id: &Reference,
        expected_revision: i64,
    ) -> Result<Asset, Error> {
        self.bounded(async {
            let permit = self.permit(auth, actor, scope, Action::Manage).await?;
            let mut tx = Operation::begin(&self.store).await?;
            tx.until(Some(permit.expires_at()))?;
            let (mut record, failure) = stopped(tx.get(scope, id).await?, expected_revision)?;
            let kind = record.pending.take().ok_or(Error::Configuration)?.kind;
            record.asset.failure = None;
            let asset = &mut record.asset;
            match (kind, failure) {
                (Kind::Create, _) => {
                    asset.lifecycle = Lifecycle::Deleted;
                    asset.processing = Processing::Missing;
                    asset.published = false;
                    asset.metadata = Metadata::new("Deleted video", "")?;
                    asset.length_seconds = 0;
                    asset.mp4_720p = false;
                    record.create_digest = tombstone_digest();
                    record.notifications.clear();
                }
                (Kind::Update, OperationFailure::RemoteMissing) => {
                    asset.processing = Processing::Missing;
                    asset.published = false;
                    asset.mp4_720p = false;
                }
                (Kind::Update, _) => {}
                (Kind::Refresh | Kind::Delete, _) => return Err(Error::Configuration),
            }
            record.next(tx.now)?;
            tx.save(&record, expected_revision).await?;
            tx.commit().await?;
            Ok(record.asset)
        })
        .await
    }
}

/// Accepts only a current record whose pending intent has stopped.
fn stopped(record: Record, expected_revision: i64) -> Result<(Record, OperationFailure), Error> {
    match record.asset.failure {
        Some(failure) if expected_revision > 0 && record.asset.revision == expected_revision => {
            Ok((record, failure))
        }
        _ => Err(Error::Conflict),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::record::{Pending, tests::record};
    use super::*;

    #[test]
    fn a_stopped_intent_is_taken_only_at_its_current_revision() {
        // A metadata update the provider refused, stopped at revision 5.
        let mut current = record();
        current.asset.pending = true;
        current.asset.failure = Some(OperationFailure::Rejected);
        current.pending = Some(Pending {
            kind: Kind::Update,
            dispatched: true,
            nonce: None,
            until: 0,
            revision: 4,
        });
        assert_eq!(current.validate(), Ok(()));
        let Ok((taken, failure)) = stopped(current.clone(), 5) else {
            panic!("the current revision is accepted");
        };
        assert_eq!(taken.asset.revision, 5);
        assert_eq!(failure, OperationFailure::Rejected);
        for expected in [4, 6, 0, -5] {
            assert_eq!(
                stopped(current.clone(), expected).err(),
                Some(Error::Conflict),
                "{expected}"
            );
        }
        assert_eq!(stopped(record(), 5).err(), Some(Error::Conflict));
    }
}
