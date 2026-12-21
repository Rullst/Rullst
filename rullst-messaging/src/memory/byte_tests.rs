//! Opt-in byte ceilings of the in-memory broker (13.1).

use super::InMemoryBroker;
use crate::{
    BrokerConfig, MessageAdmin, MessageBroker, MessagingError, PublishRequest, PurgeRequest,
    ReceiveRequest, StartPosition, SubscriptionRequest,
};
use std::time::Duration;

async fn broker(config: BrokerConfig) -> InMemoryBroker {
    let broker = InMemoryBroker::new(config);
    broker
        .subscribe(
            SubscriptionRequest::try_new("jobs", "workers", StartPosition::Earliest).unwrap(),
        )
        .await
        .unwrap();
    broker
}

fn config() -> BrokerConfig {
    BrokerConfig::try_new("bytes")
        .unwrap()
        .with_limits(100, 4, 5, 20)
        .unwrap()
}

fn publication(key: &str, bytes: usize) -> PublishRequest {
    PublishRequest::try_new("jobs", "job.ready", key, vec![7; bytes]).unwrap()
}

async fn receive_sizes(broker: &InMemoryBroker) -> Vec<usize> {
    let request =
        ReceiveRequest::try_new("jobs", "workers", "worker", 100, Duration::from_secs(30)).unwrap();
    let deliveries = broker.receive(request).await.unwrap();
    for delivery in &deliveries {
        broker.ack(delivery.ack_token()).await.unwrap();
    }
    deliveries
        .iter()
        .map(|delivery| delivery.envelope().payload().len())
        .collect()
}

#[tokio::test]
async fn retained_payload_bytes_are_bounded_and_released_by_purge() {
    let broker = broker(config().with_retained_byte_limit(25).unwrap()).await;
    broker.publish(publication("a", 10)).await.unwrap();
    broker.publish(publication("b", 10)).await.unwrap();
    let full = Err(MessagingError::CapacityExceeded {
        resource: "retained message bytes",
        limit: 25,
    });
    assert_eq!(broker.publish(publication("c", 6)).await, full);
    // An exact replay is not a new message and is not counted.
    assert!(
        broker
            .publish(publication("a", 10))
            .await
            .unwrap()
            .is_duplicate()
    );
    broker.publish(publication("c", 5)).await.unwrap();
    assert_eq!(broker.publish(publication("d", 1)).await, full);

    assert_eq!(receive_sizes(&broker).await, [10, 10, 5]);
    let purge = PurgeRequest::try_new("jobs", 2).unwrap();
    assert_eq!(broker.purge_terminal(purge).await.unwrap().removed(), 2);
    // 5 bytes remain, so exactly 20 more fit.
    broker.publish(publication("e", 20)).await.unwrap();
    assert_eq!(broker.publish(publication("f", 1)).await, full);
}

#[tokio::test]
async fn without_a_ceiling_only_the_message_count_bounds_retention() {
    let broker = broker(config()).await;
    for index in 0..50 {
        broker
            .publish(publication(&format!("job-{index}"), 20))
            .await
            .unwrap();
    }
    assert_eq!(receive_sizes(&broker).await.len(), 50);
}

#[tokio::test]
async fn receive_batches_stop_at_the_byte_ceiling_but_always_carry_one_message() {
    let broker = broker(config().with_receive_byte_limit(15).unwrap()).await;
    for (key, bytes) in [("a", 10), ("b", 5), ("c", 1), ("d", 20), ("e", 3)] {
        broker.publish(publication(key, bytes)).await.unwrap();
    }
    assert_eq!(receive_sizes(&broker).await, [10, 5]);
    assert_eq!(receive_sizes(&broker).await, [1]);
    assert_eq!(receive_sizes(&broker).await, [20]);
    assert_eq!(receive_sizes(&broker).await, [3]);
    assert!(receive_sizes(&broker).await.is_empty());
}
