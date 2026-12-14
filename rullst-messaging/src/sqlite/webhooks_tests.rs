//! Each clock reading of the webhook checks is tested on its own: a scripted
//! clock returns chosen readings first and the steady time afterwards.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::*;
use crate::{
    BrokerConfig, FailureCode, MessageBroker, PublishRequest, ReceiveRequest, StartPosition,
    SubscriptionRequest,
};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const START: i64 = 1_800_000_000_000;
const TOPIC: &str = "webhook.events";
const GROUP: &str = "webhook.receiver";

#[derive(Clone, Default)]
struct ScriptedClock(Arc<Mutex<VecDeque<i64>>>);

impl ScriptedClock {
    fn script(&self, readings: impl IntoIterator<Item = i64>) {
        *self.0.lock().unwrap() = readings.into_iter().collect();
    }
}

impl Clock for ScriptedClock {
    fn now_millis(&self) -> Result<i64> {
        Ok(self.0.lock().unwrap().pop_front().unwrap_or(START))
    }
}

struct Fixture {
    path: PathBuf,
    broker: SqliteBroker<ScriptedClock>,
    clock: ScriptedClock,
    delivery: Delivery,
}

impl Fixture {
    /// Publishes one message at `START` and leases it for 30 seconds.
    async fn leased() -> Self {
        let path = std::env::temp_dir().join(format!(
            "rullst-webhook-checks-{}.sqlite",
            uuid::Uuid::new_v4().simple()
        ));
        let url = format!("sqlite://{}", path.to_string_lossy().replace('\\', "/"));
        let clock = ScriptedClock::default();
        let config = BrokerConfig::try_new("webhook-checks").unwrap();
        let broker = SqliteBroker::connect_with_clock(url, config, clock.clone())
            .await
            .unwrap();
        broker
            .subscribe(SubscriptionRequest::try_new(TOPIC, GROUP, StartPosition::Earliest).unwrap())
            .await
            .unwrap();
        broker
            .publish(PublishRequest::try_new(TOPIC, "ready", "event-1", b"{}".to_vec()).unwrap())
            .await
            .unwrap();
        let request =
            ReceiveRequest::try_new(TOPIC, GROUP, "worker", 1, Duration::from_secs(30)).unwrap();
        let delivery = broker.receive(request).await.unwrap().pop().unwrap();
        assert_eq!(delivery.lease_expires_at_ms(), START + 30_000);
        Self {
            path,
            broker,
            clock,
            delivery,
        }
    }

    async fn validate(&self, readings: impl IntoIterator<Item = i64>) -> Result<i64> {
        self.clock.script(readings);
        self.broker
            .validate_webhook_delivery(&self.delivery, TOPIC, GROUP, 60_000)
            .await
    }

    async fn retry(&self, readings: impl IntoIterator<Item = i64>) -> Result<()> {
        self.clock.script(readings);
        let id = self.delivery.envelope().id().as_str();
        self.broker
            .retry_webhook_failure(id, TOPIC, GROUP, 60_000)
            .await
    }

    async fn close(self) {
        self.broker.close().await;
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", self.path.display()));
        }
    }
}

#[tokio::test]
async fn dispatch_check_ends_at_the_lease_and_accepts_an_advancing_clock() {
    let fixture = Fixture::leased().await;
    assert_eq!(fixture.validate([]).await, Ok(START + 30_000));
    assert_eq!(
        fixture.validate([START + 1, START + 2, START + 3]).await,
        Ok(START + 30_000)
    );
    fixture.close().await;
}

#[tokio::test]
async fn dispatch_check_refuses_any_single_reading_outside_the_lease() {
    let fixture = Fixture::leased().await;
    let expired = Err(MessagingError::LeaseExpired);
    // Before creation at the first reading, at the deadline at the second or the third.
    assert_eq!(fixture.validate([START - 1]).await, expired);
    assert_eq!(fixture.validate([START, START + 30_000]).await, expired);
    assert_eq!(
        fixture.validate([START, START, START + 30_000]).await,
        expired
    );
    assert_eq!(fixture.validate([]).await, Ok(START + 30_000));
    fixture.close().await;
}

#[tokio::test]
async fn operator_retry_checks_both_readings_against_the_delivery_window() {
    let fixture = Fixture::leased().await;
    let code = FailureCode::try_new("webhook.receiver_rejected").unwrap();
    fixture
        .broker
        .dead_letter(fixture.delivery.ack_token(), code)
        .await
        .unwrap();
    let expired = Err(MessagingError::LeaseExpired);
    assert_eq!(fixture.retry([START - 1]).await, expired);
    assert_eq!(fixture.retry([START, START + 60_000]).await, expired);
    // Both refusals rolled back, so the failure is still there to retry.
    assert_eq!(fixture.retry([START + 1, START + 2]).await, Ok(()));
    assert_eq!(fixture.retry([]).await, Err(MessagingError::LeaseNotFound));
    fixture.close().await;
}

#[tokio::test]
async fn delivery_summary_and_recent_records_cover_all_lifecycle_states() {
    use crate::webhooks::WebhookDeliveryState;

    let fixture = Fixture::leased().await;
    // 1. In-flight delivery already leased by Fixture::leased().
    let summary = fixture
        .broker
        .webhook_delivery_summary(TOPIC, GROUP)
        .await
        .unwrap();
    assert_eq!(summary.in_flight(), 1);
    assert_eq!(summary.total(), 1);

    // 2. Publish 3 more events: one stays pending, one gets cancelled, one gets acked.
    let pending = fixture
        .broker
        .publish(
            PublishRequest::try_new(TOPIC, "order.pending", "k-pending", b"{}".to_vec()).unwrap(),
        )
        .await
        .unwrap();
    let cancelled = fixture
        .broker
        .publish(
            PublishRequest::try_new(TOPIC, "order.cancelled", "k-cancel", b"{}".to_vec()).unwrap(),
        )
        .await
        .unwrap();
    let cancelled_two = fixture
        .broker
        .publish(
            PublishRequest::try_new(TOPIC, "order.cancelled.2", "k-cancel-2", b"{}".to_vec())
                .unwrap(),
        )
        .await
        .unwrap();
    let acked = fixture
        .broker
        .publish(PublishRequest::try_new(TOPIC, "order.acked", "k-acked", b"{}".to_vec()).unwrap())
        .await
        .unwrap();
    fixture
        .broker
        .cancel_webhook(cancelled.id().as_str(), TOPIC, GROUP)
        .await
        .unwrap();
    fixture
        .broker
        .cancel_webhook(cancelled_two.id().as_str(), TOPIC, GROUP)
        .await
        .unwrap();

    // Dead-letter the initially leased delivery.
    let code = FailureCode::try_new("webhook.receiver_rejected").unwrap();
    fixture
        .broker
        .dead_letter(fixture.delivery.ack_token(), code)
        .await
        .unwrap();

    // Receive and ack `order.acked` (after receiving `order.pending`, leave one pending by
    // publishing a 5th event, and keep one leased in_flight).
    let leased_one = fixture
        .broker
        .receive(
            ReceiveRequest::try_new(TOPIC, GROUP, "worker-2", 1, Duration::from_secs(30)).unwrap(),
        )
        .await
        .unwrap()
        .pop()
        .unwrap();
    fixture.broker.ack(leased_one.ack_token()).await.unwrap();
    let in_flight = fixture
        .broker
        .receive(
            ReceiveRequest::try_new(TOPIC, GROUP, "worker-2", 1, Duration::from_secs(30)).unwrap(),
        )
        .await
        .unwrap()
        .pop()
        .unwrap();
    assert_eq!(in_flight.envelope().id(), acked.id());
    assert_eq!(leased_one.envelope().id(), pending.id());
    let still_pending = fixture
        .broker
        .publish(PublishRequest::try_new(TOPIC, "order.new", "k-new", b"{}".to_vec()).unwrap())
        .await
        .unwrap();

    let summary = fixture
        .broker
        .webhook_delivery_summary(TOPIC, GROUP)
        .await
        .unwrap();
    assert_eq!(summary.pending(), 1);
    assert_eq!(summary.in_flight(), 1);
    assert_eq!(summary.delivered(), 1);
    assert_eq!(summary.dead_lettered(), 1);
    assert_eq!(summary.cancelled(), 2);
    assert_eq!(summary.total(), 6);

    let recent = fixture
        .broker
        .recent_webhook_deliveries(TOPIC, GROUP, 10)
        .await
        .unwrap();
    assert_eq!(recent.len(), 6);
    assert_eq!(recent[0].delivery_id(), still_pending.id().as_str());
    assert_eq!(recent[0].event_kind(), "order.new");
    assert_eq!(recent[0].state(), WebhookDeliveryState::Pending);
    assert_eq!(recent[0].state().as_str(), "pending");
    assert_eq!(recent[0].attempts(), 0);
    assert!(!recent[0].can_retry());
    assert_eq!(recent[0].published_at_ms(), START);
    assert_eq!(recent[0].failure_code(), None);
    assert_eq!(recent[0].failed_at_ms(), None);

    let states: Vec<_> = recent
        .iter()
        .map(|r| (r.state(), r.state().as_str(), r.can_retry()))
        .collect();
    assert_eq!(
        states,
        vec![
            (WebhookDeliveryState::Pending, "pending", false),
            (WebhookDeliveryState::InFlight, "in_flight", false),
            (WebhookDeliveryState::Cancelled, "cancelled", false),
            (WebhookDeliveryState::Cancelled, "cancelled", false),
            (WebhookDeliveryState::Delivered, "delivered", false),
            (WebhookDeliveryState::DeadLettered, "dead_lettered", true),
        ]
    );
    assert_eq!(recent[5].failure_code(), Some("webhook.receiver_rejected"));
    assert_eq!(recent[5].attempts(), 1);
    assert_eq!(recent[5].failed_at_ms(), Some(START));

    // Invalid state fails closed with CorruptStorage.
    assert!(matches!(
        parse_delivery_state("unknown", None),
        Err(MessagingError::CorruptStorage { .. })
    ));

    fixture.close().await;
}
