//! The default body of a `MessageAdmin` method added after 13.0.

use crate::{
    AckToken, BrokerConfig, DeadLetter, DeadLetterQuery, Delivery, FailureCode, InMemoryBroker,
    MessageAdmin, MessageBroker, MessagingError, PublishReceipt, PublishRequest, PurgeReceipt,
    PurgeRequest, ReceiveRequest, Result, RetireGroupRequest, RetryDisposition,
    SubscriptionReceipt, SubscriptionRequest,
};
use std::time::Duration;

/// An implementation written against 13.0, which has no `retire_group`.
struct External(InMemoryBroker);

impl MessageBroker for External {
    async fn publish(&self, request: PublishRequest) -> Result<PublishReceipt> {
        self.0.publish(request).await
    }

    async fn subscribe(&self, request: SubscriptionRequest) -> Result<SubscriptionReceipt> {
        self.0.subscribe(request).await
    }

    async fn receive(&self, request: ReceiveRequest) -> Result<Vec<Delivery>> {
        self.0.receive(request).await
    }

    async fn ack(&self, token: &AckToken) -> Result<()> {
        self.0.ack(token).await
    }

    async fn retry(
        &self,
        token: &AckToken,
        delay: Duration,
        failure_code: FailureCode,
    ) -> Result<RetryDisposition> {
        self.0.retry(token, delay, failure_code).await
    }

    async fn dead_letter(&self, token: &AckToken, failure_code: FailureCode) -> Result<()> {
        self.0.dead_letter(token, failure_code).await
    }
}

impl MessageAdmin for External {
    async fn dead_letters(&self, query: DeadLetterQuery) -> Result<Vec<DeadLetter>> {
        self.0.dead_letters(query).await
    }

    async fn purge_terminal(&self, request: PurgeRequest) -> Result<PurgeReceipt> {
        self.0.purge_terminal(request).await
    }
}

#[tokio::test]
async fn an_implementation_without_group_retirement_reports_it_unsupported() {
    let broker = External(InMemoryBroker::new(
        BrokerConfig::try_new("external").unwrap(),
    ));
    broker
        .subscribe(
            SubscriptionRequest::try_new("jobs", "workers", crate::StartPosition::Earliest)
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(
        broker
            .retire_group(RetireGroupRequest::try_new("jobs", "workers").unwrap())
            .await,
        Err(MessagingError::Unsupported {
            operation: "retire consumer group",
        })
    );
    assert_eq!(
        MessagingError::Unsupported {
            operation: "retire consumer group",
        }
        .to_string(),
        "messaging operation retire consumer group is not supported by this broker"
    );
}
