use rullst_messaging::{
    Clock, DeadLetterQuery, FailureCode, MessageAdmin, MessageBroker, MessagingError,
    PublishRequest, PurgeRequest, ReceiveRequest, Result, RetireGroupRequest, StartPosition,
    SubscriptionRequest,
};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct ManualClock(Arc<AtomicI64>);

impl ManualClock {
    pub fn new(now_millis: i64) -> Self {
        Self(Arc::new(AtomicI64::new(now_millis)))
    }

    pub fn advance(&self, millis: i64) {
        self.0.fetch_add(millis, Ordering::SeqCst);
    }
}

impl Clock for ManualClock {
    fn now_millis(&self) -> Result<i64> {
        Ok(self.0.load(Ordering::SeqCst))
    }
}

pub async fn run_core_contract<B>(broker: &B)
where
    B: MessageBroker + MessageAdmin,
{
    let alpha = SubscriptionRequest::try_new("orders", "alpha", StartPosition::Earliest)
        .expect("valid alpha subscription");
    let beta = SubscriptionRequest::try_new("orders", "beta", StartPosition::Earliest)
        .expect("valid beta subscription");
    assert!(
        broker
            .subscribe(alpha.clone())
            .await
            .expect("alpha")
            .was_created()
    );
    assert!(broker.subscribe(beta).await.expect("beta").was_created());
    assert!(
        !broker
            .subscribe(alpha)
            .await
            .expect("alpha replay")
            .was_created()
    );
    assert_eq!(
        broker
            .dead_letters(DeadLetterQuery::try_new("orders", "missing", 10).expect("missing query"))
            .await,
        Err(MessagingError::SubscriptionNotFound)
    );

    let request = PublishRequest::try_new(
        "orders",
        "order.created",
        "order/42/v1",
        br#"{"secret":"payload-marker"}"#.to_vec(),
    )
    .expect("valid publication")
    .with_content_type("application/json")
    .expect("valid content type")
    .with_header("trace-id", "private-header-marker")
    .expect("valid header");
    let first = broker
        .publish(request.clone())
        .await
        .expect("first publish");
    let replay = broker.publish(request.clone()).await.expect("exact replay");
    assert!(!first.is_duplicate());
    assert!(replay.is_duplicate());
    assert_eq!(first.id(), replay.id());

    let conflict = PublishRequest::try_new(
        "orders",
        "order.created",
        "order/42/v1",
        b"different".to_vec(),
    )
    .expect("valid conflict shape");
    assert_eq!(
        broker.publish(conflict).await,
        Err(MessagingError::IdempotencyConflict)
    );

    let receive_alpha =
        ReceiveRequest::try_new("orders", "alpha", "worker-a", 10, Duration::from_secs(30))
            .expect("valid receive");
    let receive_beta =
        ReceiveRequest::try_new("orders", "beta", "worker-b", 10, Duration::from_secs(30))
            .expect("valid receive");
    let alpha_messages = broker.receive(receive_alpha).await.expect("alpha receive");
    let beta_messages = broker.receive(receive_beta).await.expect("beta receive");
    assert_eq!(alpha_messages.len(), 1);
    assert_eq!(beta_messages.len(), 1);
    assert_eq!(alpha_messages[0].envelope().id(), first.id());
    assert_eq!(beta_messages[0].envelope().id(), first.id());
    assert_eq!(alpha_messages[0].envelope().schema(), "rullst.messaging.v1");

    let debug = format!("{:?}", alpha_messages[0]);
    assert!(!debug.contains("payload-marker"));
    assert!(!debug.contains("private-header-marker"));
    assert!(!debug.contains("order/42/v1"));

    broker
        .ack(alpha_messages[0].ack_token())
        .await
        .expect("alpha ack");
    assert_eq!(
        broker.ack(alpha_messages[0].ack_token()).await,
        Err(MessagingError::LeaseNotFound)
    );
    broker
        .dead_letter(
            beta_messages[0].ack_token(),
            FailureCode::try_new("handler.rejected").expect("failure code"),
        )
        .await
        .expect("beta dead letter");

    let dead = broker
        .dead_letters(DeadLetterQuery::try_new("orders", "beta", 10).expect("query"))
        .await
        .expect("dead letters");
    assert_eq!(dead.len(), 1);
    assert_eq!(dead[0].failure_code().as_str(), "handler.rejected");
    let purge = broker
        .purge_terminal(PurgeRequest::try_new("orders", 10).expect("purge"))
        .await
        .expect("purge terminal");
    assert_eq!(purge.removed(), 1);
}

/// Group retirement (13.1). The broker allows 3 retained messages and 2
/// subscriptions in its namespace and starts empty.
pub async fn run_retire_contract<B>(broker: &B)
where
    B: MessageBroker + MessageAdmin,
{
    let subscribe = |topic: &str, group: &str, start| {
        SubscriptionRequest::try_new(topic, group, start).expect("valid subscription")
    };
    let publish = |topic: &str, key: &str| {
        PublishRequest::try_new(topic, "event.created", key, b"retire".to_vec())
            .expect("valid publication")
    };
    let receive = |group: &str, limit: usize| {
        ReceiveRequest::try_new("orders", group, "worker", limit, Duration::from_secs(30))
            .expect("valid receive")
    };
    let retire =
        |topic: &str, group: &str| RetireGroupRequest::try_new(topic, group).expect("retire");
    let purge = |topic: &str| PurgeRequest::try_new(topic, 10).expect("purge");

    for group in ["a", "b"] {
        broker
            .subscribe(subscribe("orders", group, StartPosition::Earliest))
            .await
            .expect("subscribe");
    }
    for key in ["orders/1", "orders/2", "orders/3"] {
        broker
            .publish(publish("orders", key))
            .await
            .expect("publish");
    }
    for delivery in broker.receive(receive("a", 10)).await.expect("receive a") {
        broker.ack(delivery.ack_token()).await.expect("ack a");
    }
    let held = broker.receive(receive("b", 1)).await.expect("receive b");
    assert_eq!(held.len(), 1);

    // Group b never finishes, so nothing is terminal and the namespace is full.
    assert_eq!(
        broker
            .purge_terminal(purge("orders"))
            .await
            .expect("purge")
            .removed(),
        0
    );
    assert_eq!(
        broker.publish(publish("invoices", "invoices/1")).await,
        Err(MessagingError::CapacityExceeded {
            resource: "retained messages",
            limit: 3,
        })
    );

    let receipt = broker
        .retire_group(retire("orders", "b"))
        .await
        .expect("retire b");
    assert!(receipt.was_retired());
    assert_eq!(receipt.unfinished(), 3, "one in flight and two pending");
    assert_eq!(
        broker.ack(held[0].ack_token()).await,
        Err(MessagingError::LeaseNotFound)
    );
    assert_eq!(
        broker
            .dead_letters(DeadLetterQuery::try_new("orders", "b", 10).expect("query"))
            .await,
        Err(MessagingError::SubscriptionNotFound)
    );
    let again = broker
        .retire_group(retire("orders", "b"))
        .await
        .expect("repeat");
    assert!(!again.was_retired());
    assert_eq!(again.unfinished(), 0);

    assert_eq!(
        broker
            .purge_terminal(purge("orders"))
            .await
            .expect("purge")
            .removed(),
        3
    );
    broker
        .publish(publish("invoices", "invoices/1"))
        .await
        .expect("publication admitted after purge");

    // The retired group's subscription slot is free again, once.
    assert!(
        broker
            .subscribe(subscribe("orders", "c", StartPosition::Latest))
            .await
            .expect("slot released")
            .was_created()
    );
    assert_eq!(
        broker
            .subscribe(subscribe("orders", "b", StartPosition::Latest))
            .await,
        Err(MessagingError::CapacityExceeded {
            resource: "message subscriptions",
            limit: 2,
        })
    );
    for group in ["a", "c"] {
        let receipt = broker
            .retire_group(retire("orders", group))
            .await
            .expect("retire");
        assert!(receipt.was_retired());
        assert_eq!(receipt.unfinished(), 0);
    }

    // Retiring a topic's last group leaves its messages retained, as for any
    // topic without groups; a future-only group makes them terminal.
    broker
        .subscribe(subscribe("audit", "x", StartPosition::Earliest))
        .await
        .expect("subscribe x");
    broker
        .publish(publish("audit", "audit/1"))
        .await
        .expect("publish audit");
    let receipt = broker
        .retire_group(retire("audit", "x"))
        .await
        .expect("retire x");
    assert_eq!(receipt.unfinished(), 1);
    assert_eq!(
        broker
            .purge_terminal(purge("audit"))
            .await
            .expect("purge")
            .removed(),
        0
    );
    broker
        .subscribe(subscribe("audit", "y", StartPosition::Latest))
        .await
        .expect("subscribe y");
    assert_eq!(
        broker
            .purge_terminal(purge("audit"))
            .await
            .expect("purge")
            .removed(),
        1
    );
}
