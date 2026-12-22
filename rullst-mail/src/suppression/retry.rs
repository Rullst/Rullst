//! The guard's bounded retry of a lookup the store could not answer.

use super::{SuppressionError, SuppressionRecord, SuppressionStore};
use std::time::Duration;
use tokio::time::Instant;

/// The pauses before the second and third lookup of one recipient.
const PAUSES: [Duration; 2] = [Duration::from_millis(200), Duration::from_secs(1)];

/// How long one guard check may spend on lookups and pauses.
const BUDGET: Duration = Duration::from_secs(15);

/// Looks `recipient` up, and looks again after a pause while the store
/// reports `StorageUnavailable` (a pool or lock wait that ran out, a lost
/// connection), at most three times within [`BUDGET`]. Only the read is
/// repeated, never a send. Other errors and answers return at once.
pub(super) async fn lookup<S: SuppressionStore>(
    store: &S,
    recipient: &str,
) -> Result<Option<SuppressionRecord>, SuppressionError> {
    let deadline = Instant::now() + BUDGET;
    let mut pauses = PAUSES.iter();
    loop {
        let result = tokio::time::timeout_at(deadline, store.lookup(recipient))
            .await
            .unwrap_or(Err(SuppressionError::StorageUnavailable(
                "lookup retry deadline",
            )));
        let Err(SuppressionError::StorageUnavailable(_)) = result else {
            return result;
        };
        match pauses.next() {
            Some(pause) if Instant::now() + *pause < deadline => tokio::time::sleep(*pause).await,
            _ => return result,
        }
    }
}
