//! Opt-in byte ceilings of the SQLite broker (13.1).
#![cfg(feature = "sqlite")]

#[allow(dead_code)]
mod sqlite_support;

use rullst_messaging::{
    BrokerConfig, MessageAdmin, MessageBroker, MessagingError, MessagingKeyring,
    MessagingStorageKey, PublishRequest, PurgeRequest, ReceiveRequest, SqliteBroker, StartPosition,
    SubscriptionRequest,
};
use sqlite_support::{cleanup, config_with_limits, fixture};
use std::time::Duration;

fn publication(key: &str, bytes: usize) -> PublishRequest {
    PublishRequest::try_new("jobs", "job.ready", key, vec![7; bytes]).expect("publication")
}

async fn subscribed(broker: &SqliteBroker) {
    broker
        .subscribe(
            SubscriptionRequest::try_new("jobs", "workers", StartPosition::Earliest)
                .expect("subscription"),
        )
        .await
        .expect("subscribe");
}

async fn receive_sizes(broker: &SqliteBroker) -> Vec<usize> {
    let request =
        ReceiveRequest::try_new("jobs", "workers", "worker", 100, Duration::from_secs(30))
            .expect("receive request");
    let deliveries = broker.receive(request).await.expect("receive");
    for delivery in &deliveries {
        broker.ack(delivery.ack_token()).await.expect("ack");
    }
    deliveries
        .iter()
        .map(|delivery| delivery.envelope().payload().len())
        .collect()
}

fn limits(namespace: &str) -> BrokerConfig {
    config_with_limits(namespace, 100, 4, 3, 20)
}

#[tokio::test]
async fn retained_payload_bytes_are_bounded_and_released_by_purge() {
    let (path, url) = fixture("retained-bytes");
    let config = limits("retained-bytes")
        .with_retained_byte_limit(25)
        .expect("byte limit");
    let broker = SqliteBroker::connect(url, config).await.expect("open");
    subscribed(&broker).await;
    broker.publish(publication("a", 10)).await.expect("a");
    broker.publish(publication("b", 10)).await.expect("b");
    let full = Err(MessagingError::CapacityExceeded {
        resource: "retained message bytes",
        limit: 25,
    });
    assert_eq!(broker.publish(publication("c", 6)).await, full);
    assert!(
        broker
            .publish(publication("a", 10))
            .await
            .expect("replay")
            .is_duplicate()
    );
    broker.publish(publication("c", 5)).await.expect("c");
    assert_eq!(broker.publish(publication("d", 1)).await, full);

    assert_eq!(receive_sizes(&broker).await, [10, 10, 5]);
    let purge = PurgeRequest::try_new("jobs", 2).expect("purge");
    assert_eq!(
        broker.purge_terminal(purge).await.expect("purge").removed(),
        2
    );
    broker.publish(publication("e", 20)).await.expect("e");
    assert_eq!(broker.publish(publication("f", 1)).await, full);
    broker.close().await;
    cleanup(&path);
}

#[tokio::test]
async fn encrypted_storage_counts_its_stored_payload_column() {
    let (path, url) = fixture("encrypted-retained-bytes");
    let config = limits("encrypted-retained-bytes")
        .with_retained_byte_limit(20)
        .expect("byte limit");
    let keyring =
        MessagingKeyring::new(MessagingStorageKey::try_new("key-1", [3; 32]).expect("key"));
    let broker = SqliteBroker::connect_encrypted(url, config, keyring)
        .await
        .expect("open");
    subscribed(&broker).await;
    // The sealed record adds the headers, nonce and tag to the 20 payload
    // bytes, so it does not fit a 20-byte ceiling.
    assert_eq!(
        broker.publish(publication("a", 20)).await,
        Err(MessagingError::CapacityExceeded {
            resource: "retained message bytes",
            limit: 20,
        })
    );
    broker.close().await;
    cleanup(&path);
}

#[tokio::test]
async fn receive_batches_stop_at_the_byte_ceiling_but_always_carry_one_message() {
    let (path, url) = fixture("receive-bytes");
    let config = limits("receive-bytes")
        .with_receive_byte_limit(15)
        .expect("byte limit");
    let broker = SqliteBroker::connect(url, config).await.expect("open");
    subscribed(&broker).await;
    for (key, bytes) in [("a", 10), ("b", 5), ("c", 1), ("d", 20), ("e", 3)] {
        broker
            .publish(publication(key, bytes))
            .await
            .expect("publish");
    }
    assert_eq!(receive_sizes(&broker).await, [10, 5]);
    assert_eq!(receive_sizes(&broker).await, [1]);
    assert_eq!(receive_sizes(&broker).await, [20]);
    assert_eq!(receive_sizes(&broker).await, [3]);
    assert!(receive_sizes(&broker).await.is_empty());
    broker.close().await;
    cleanup(&path);
}

#[tokio::test]
async fn without_ceilings_bytes_are_not_counted() {
    let (path, url) = fixture("unbounded-bytes");
    let broker = SqliteBroker::connect(url, limits("unbounded-bytes"))
        .await
        .expect("open");
    subscribed(&broker).await;
    for index in 0..30 {
        broker
            .publish(publication(&format!("job-{index}"), 20))
            .await
            .expect("publish");
    }
    assert_eq!(receive_sizes(&broker).await.len(), 30);
    broker.close().await;
    cleanup(&path);
}
