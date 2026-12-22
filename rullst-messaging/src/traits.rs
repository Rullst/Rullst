//! Static-dispatch broker and administration boundaries.

use crate::{
    AckToken, DeadLetter, DeadLetterQuery, Delivery, FailureCode, MessagingError, PublishReceipt,
    PublishRequest, PurgeReceipt, PurgeRequest, ReceiveRequest, Result, RetireGroupReceipt,
    RetireGroupRequest, RetryDisposition, SubscriptionReceipt, SubscriptionRequest,
};
use std::future::Future;
use std::time::Duration;

/// Broker operations shared by local fixtures, durable stores and remote adapters.
///
/// Delivery is at least once. A handler can finish its external effect and lose its lease before
/// acknowledgement, so consumers must use the envelope ID or a stable domain key carried in the
/// application payload at their own side-effect boundary.
pub trait MessageBroker: Send + Sync {
    /// Publishes exactly one bounded message, deduplicated by topic and idempotency key.
    fn publish(
        &self,
        request: PublishRequest,
    ) -> impl Future<Output = Result<PublishReceipt>> + Send;

    /// Registers an idempotent consumer-group view of one topic.
    fn subscribe(
        &self,
        request: SubscriptionRequest,
    ) -> impl Future<Output = Result<SubscriptionReceipt>> + Send;

    /// Claims a bounded batch for one consumer using expiring single-use acknowledgement leases.
    fn receive(
        &self,
        request: ReceiveRequest,
    ) -> impl Future<Output = Result<Vec<Delivery>>> + Send;

    /// Acknowledges one currently valid lease.
    fn ack(&self, token: &AckToken) -> impl Future<Output = Result<()>> + Send;

    /// Returns a valid lease for bounded delayed retry or automatic dead-lettering.
    fn retry(
        &self,
        token: &AckToken,
        delay: Duration,
        failure_code: FailureCode,
    ) -> impl Future<Output = Result<RetryDisposition>> + Send;

    /// Moves one valid lease directly to the consumer group's dead-letter view.
    fn dead_letter(
        &self,
        token: &AckToken,
        failure_code: FailureCode,
    ) -> impl Future<Output = Result<()>> + Send;
}

/// Explicit operational surfaces that are intentionally separate from the hot delivery path.
pub trait MessageAdmin: MessageBroker {
    /// Lists bounded dead letters without exposing acknowledgement capabilities.
    fn dead_letters(
        &self,
        query: DeadLetterQuery,
    ) -> impl Future<Output = Result<Vec<DeadLetter>>> + Send;

    /// Removes retained messages terminal for every currently registered group.
    ///
    /// A group that nothing consumes keeps the later messages of its topic
    /// from becoming terminal until it is removed with
    /// [`retire_group`](Self::retire_group). A topic with no registered group
    /// is never purged. Purging also removes each message's idempotency
    /// record: a later publication with the same key is a new message with a
    /// new envelope ID.
    fn purge_terminal(
        &self,
        request: PurgeRequest,
    ) -> impl Future<Output = Result<PurgeReceipt>> + Send;

    /// Removes one consumer group of a topic with its pending, in-flight and
    /// dead-letter state (13.1).
    ///
    /// Messages the group had not finished no longer wait for it, so
    /// [`purge_terminal`](Self::purge_terminal) can remove them once the
    /// topic's other groups have finished them, and the group's subscription
    /// slot is released. Its outstanding acknowledgement tokens answer
    /// [`MessagingError::LeaseNotFound`] and its dead letters can no longer be
    /// listed. Retiring an unregistered group changes nothing and returns a
    /// receipt whose [`was_retired`](RetireGroupReceipt::was_retired) is
    /// `false`, so a repeated call is safe. Subscribing the same name again
    /// registers a new group that starts from its own `StartPosition`.
    ///
    /// The default body returns [`MessagingError::Unsupported`]; the brokers
    /// of this crate implement it.
    fn retire_group(
        &self,
        request: RetireGroupRequest,
    ) -> impl Future<Output = Result<RetireGroupReceipt>> + Send {
        let _ = request;
        std::future::ready(Err(MessagingError::Unsupported {
            operation: "retire consumer group",
        }))
    }
}

#[cfg(test)]
#[path = "traits_tests.rs"]
mod tests;
