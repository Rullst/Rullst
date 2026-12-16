//! Queues an operator retry together with its audit row.

use rullst_messaging::webhooks::{WebhookDeliveryState, WebhookError, WebhookOutbox};

/// What became of one operator retry.
pub(crate) enum RetryOutcome {
    /// The delivery is queued again; `audited` is false when a required
    /// audit row could not be committed after that.
    Queued { audited: bool },
    /// The delivery was not queued; the audit row was rolled back.
    Refused(WebhookError),
    /// The retry task stopped before it reported.
    Interrupted,
}

/// Queues the retry and then commits or rolls back `audit`, in a task of
/// its own, so a client that disconnects cannot stop it between the two.
pub(crate) async fn spawn_retry(
    outbox: WebhookOutbox,
    delivery_id: String,
    audit: Option<rullst_orm::db::Transaction<'static>>,
) -> RetryOutcome {
    tokio::spawn(async move {
        match retry_result(&outbox, &delivery_id).await {
            Ok(()) => {
                let audited = match audit {
                    Some(transaction) => transaction.commit().await.is_ok(),
                    None => true,
                };
                RetryOutcome::Queued { audited }
            }
            Err(error) => {
                if let Some(transaction) = audit {
                    let _ = transaction.rollback().await;
                }
                RetryOutcome::Refused(error)
            }
        }
    })
    .await
    .unwrap_or(RetryOutcome::Interrupted)
}

/// The outbox's answer, except that a timeout after which the delivery is
/// found queued again (its commit finished after the outbox stopped
/// waiting) counts as queued.
pub(crate) async fn retry_result(
    outbox: &WebhookOutbox,
    delivery_id: &str,
) -> Result<(), WebhookError> {
    match outbox.retry_failed(delivery_id).await {
        Err(WebhookError::Timeout) => match is_queued(outbox, delivery_id).await {
            Some(true) => Ok(()),
            _ => Err(WebhookError::Timeout),
        },
        other => other,
    }
}

/// Whether the delivery is waiting, being sent or delivered, from the 100
/// most recent deliveries; `None` when it is not among them or the outbox
/// cannot be read.
async fn is_queued(outbox: &WebhookOutbox, delivery_id: &str) -> Option<bool> {
    let records = outbox.recent_deliveries(100).await.ok()?;
    let record = records
        .iter()
        .find(|record| record.delivery_id() == delivery_id)?;
    Some(matches!(
        record.state(),
        WebhookDeliveryState::Pending
            | WebhookDeliveryState::InFlight
            | WebhookDeliveryState::Delivered
    ))
}

#[cfg(test)]
#[path = "retry_tests.rs"]
mod tests;
