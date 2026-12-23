use async_trait::async_trait;
use rullst_core::queue::{Queue, QueueDriver, QueueError, QueuedJob, Worker};
use rullst_mail::drivers::FailoverDriver;
use rullst_mail::{
    AttachmentInspectionGuard, BoundedMailObserver, InMemorySuppressionStore,
    LocalAttachmentInspector, Mail, MailDriver, MailError, Message, ObservedMailDriver,
    OfflineMailMock, ResendDriver, SuppressionGuard, TenantMailResolver, register_mail_handler,
};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct Capture(Arc<Mutex<Vec<String>>>);
#[async_trait]
impl MailDriver for Capture {
    async fn send(&self, _: &Message) -> Result<(), MailError> {
        panic!("stable identity must reach the underlying provider");
    }
    async fn send_with_delivery_id(&self, _: &Message, identity: &str) -> Result<(), MailError> {
        self.0.lock().unwrap().push(identity.into());
        Ok(())
    }
    async fn send_for_tenant_with_delivery_id(
        &self,
        tenant: &str,
        _: &Message,
        identity: &str,
    ) -> Result<(), MailError> {
        self.0.lock().unwrap().push(format!("{tenant}:{identity}"));
        Ok(())
    }
}

#[tokio::test]
async fn nested_delivery_wrappers_preserve_provider_idempotency() {
    let captured = Arc::new(Mutex::new(Vec::new()));
    let observer = BoundedMailObserver::new(4).unwrap();
    let driver = TenantMailResolver::with_default(FailoverDriver::new(
        ObservedMailDriver::try_new("capture", Capture(captured.clone()), observer.clone())
            .unwrap(),
    ));
    let message = Message::new()
        .to("member@example.com")
        .subject("Account notice");
    driver
        .send_with_delivery_id(&message, "opaque_delivery_123456")
        .await
        .unwrap();
    assert_eq!(*captured.lock().unwrap(), ["opaque_delivery_123456"]);
    assert_eq!(observer.snapshot().unwrap().observations().len(), 1);
    assert!(
        driver
            .send_with_delivery_id(&message, "invalid")
            .await
            .is_err()
    );
    assert_eq!(captured.lock().unwrap().len(), 1);
}

/// Every built-in wrapper hands a tenant's driver the tenant and the identity.
#[tokio::test]
async fn nested_delivery_wrappers_preserve_the_tenant_and_the_identity() {
    let captured = Arc::new(Mutex::new(Vec::new()));
    let observer = BoundedMailObserver::new(4).unwrap();
    let inspected = AttachmentInspectionGuard::new(
        Capture(captured.clone()),
        LocalAttachmentInspector::strict(),
    );
    let store = InMemorySuppressionStore::new(4, 4).unwrap();
    let suppressed = SuppressionGuard::new(inspected, store);
    let driver = TenantMailResolver::new();
    let observed = ObservedMailDriver::try_new("capture", suppressed, observer.clone()).unwrap();
    driver
        .register("tenant_acme", FailoverDriver::new(observed))
        .unwrap();
    let message = Message::new()
        .to("member@example.com")
        .subject("Account notice");
    let identity = "opaque_delivery_123456";
    driver
        .send_for_tenant_with_delivery_id("tenant_acme", &message, identity)
        .await
        .unwrap();
    assert_eq!(
        *captured.lock().unwrap(),
        ["tenant_acme:opaque_delivery_123456"]
    );
    let observed = observer.snapshot().unwrap();
    assert_eq!(observed.observations().len(), 1);
    assert!(observed.observations()[0].tenant_scoped());
    for (tenant, identity) in [("tenant_acme", "invalid"), ("tenant_other", identity)] {
        assert!(
            driver
                .send_for_tenant_with_delivery_id(tenant, &message, identity)
                .await
                .is_err()
        );
    }
    assert_eq!(captured.lock().unwrap().len(), 1);
}

/// A 13.0 driver, which has no tenant route with an identity, keeps the
/// tenant; Resend's offline mock accepts the route.
#[tokio::test]
async fn drivers_without_the_tenant_identity_route_keep_the_tenant() {
    struct TenantOnly(Arc<Mutex<Vec<String>>>);
    #[async_trait]
    impl MailDriver for TenantOnly {
        async fn send(&self, _: &Message) -> Result<(), MailError> {
            panic!("the tenant route must be used");
        }
        async fn send_for_tenant(&self, tenant: &str, _: &Message) -> Result<(), MailError> {
            self.0.lock().unwrap().push(tenant.into());
            Ok(())
        }
    }
    let tenants = Arc::new(Mutex::new(Vec::new()));
    let driver = TenantOnly(tenants.clone());
    let message = Message::new()
        .to("member@example.com")
        .from("site@example.com")
        .subject("tenant identity route")
        .text("body");
    let identity = "opaque_delivery_123456";
    driver
        .send_for_tenant_with_delivery_id("tenant_acme", &message, identity)
        .await
        .unwrap();
    assert!(
        driver
            .send_for_tenant_with_delivery_id("tenant_acme", &message, "invalid")
            .await
            .is_err()
    );
    assert_eq!(*tenants.lock().unwrap(), ["tenant_acme"]);

    let resend = ResendDriver::try_new("mock_resend").unwrap();
    for (tenant, identity, accepted) in [
        ("tenant_acme", identity, true),
        ("../escape", identity, false),
        ("tenant_acme", "invalid", false),
    ] {
        let result = resend
            .send_for_tenant_with_delivery_id(tenant, &message, identity)
            .await;
        assert_eq!(result.is_ok(), accepted, "{tenant} {identity}");
    }
    let sent = OfflineMailMock::deliveries().unwrap();
    let sent = sent
        .iter()
        .filter(|delivery| delivery.message.subject == "tenant identity route");
    assert_eq!(sent.count(), 1);
}

/// Keeps a failed job for `retry_all`, as a durable queue does.
#[derive(Clone, Default)]
struct RetryQueue {
    pending: Arc<Mutex<VecDeque<QueuedJob>>>,
    failed: Arc<Mutex<Vec<QueuedJob>>>,
    claimed: Arc<Mutex<Vec<QueuedJob>>>,
    completed: Arc<Mutex<usize>>,
}

impl RetryQueue {
    fn retry_all(&self) {
        let failed = std::mem::take(&mut *self.failed.lock().unwrap());
        self.pending.lock().unwrap().extend(failed);
    }
}

#[async_trait]
impl QueueDriver for RetryQueue {
    async fn push(&self, id: &str, name: &str, payload: &str) -> Result<(), QueueError> {
        let payload = serde_json::from_str(payload).unwrap();
        let job = QueuedJob::new(id, name, payload, 0);
        self.pending.lock().unwrap().push_back(job);
        Ok(())
    }
    async fn pop(&self) -> Result<Option<QueuedJob>, QueueError> {
        let job = self.pending.lock().unwrap().pop_front();
        self.claimed.lock().unwrap().extend(job.clone());
        Ok(job)
    }
    async fn mark_complete(&self, _: &str) -> Result<(), QueueError> {
        *self.completed.lock().unwrap() += 1;
        Ok(())
    }
    async fn mark_failed(&self, id: &str, _: &str) -> Result<(), QueueError> {
        let mut claimed = self.claimed.lock().unwrap();
        let index = claimed.iter().position(|job| job.id == id).unwrap();
        self.failed.lock().unwrap().push(claimed.remove(index));
        Ok(())
    }
    async fn pending_count(&self) -> Result<u64, QueueError> {
        Ok(self.pending.lock().unwrap().len() as u64)
    }
}

/// Accepts every message but loses the first response to each identity.
struct LostResponse(Arc<Mutex<Vec<String>>>);
#[async_trait]
impl MailDriver for LostResponse {
    async fn send(&self, _: &Message) -> Result<(), MailError> {
        panic!("a queued job must carry its identity");
    }
    async fn send_with_delivery_id(&self, _: &Message, identity: &str) -> Result<(), MailError> {
        let mut seen = self.0.lock().unwrap();
        let first = !seen.iter().any(|earlier| earlier == identity);
        seen.push(identity.into());
        if first {
            return Err(MailError::TransportError {
                provider: "capture",
                message: "response lost".into(),
            });
        }
        Ok(())
    }
}

#[tokio::test]
async fn a_repeated_queue_job_keeps_its_identity_and_another_job_has_its_own() {
    let identities = Arc::new(Mutex::new(Vec::new()));
    Mail::set_driver(Box::new(LostResponse(identities.clone())));
    let jobs = RetryQueue::default();
    let queue = Queue::custom(Box::new(jobs.clone()));
    let message = Message::new()
        .to("member@example.com")
        .from("site@example.com")
        .subject("Account notice")
        .text("body");
    Mail::enqueue(&queue, message.clone()).await.unwrap();
    Mail::enqueue(&queue, message).await.unwrap();

    let mut worker = Worker::new(&queue).max_concurrency(1).poll_interval(5);
    register_mail_handler(&mut worker);
    let handle = worker.run().unwrap();
    tokio::time::timeout(Duration::from_secs(20), async {
        while *jobs.completed.lock().unwrap() < 2 {
            jobs.retry_all();
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("both jobs complete");
    // The first attempts are reported as processing errors.
    let _ = handle.shutdown().await;
    Mail::reset_driver();

    let mut identities = identities.lock().unwrap().clone();
    assert_eq!(identities.len(), 4);
    identities.sort();
    assert_eq!(identities[0], identities[1]);
    assert_eq!(identities[2], identities[3]);
    assert_ne!(identities[0], identities[2]);
    assert!(identities[0].starts_with("mail_"));
}
