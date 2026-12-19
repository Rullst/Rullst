use super::*;
use crate::{
    BrokerConfig, DeadLetterQuery, IdempotencyKey, MessageAdmin, MessageBroker, MessageId,
    MessagingError, MessagingKeyring, PublishReceipt, PublishRequest, SqliteBroker, StartPosition,
    SubscriptionRequest,
};

pub(super) const EVENTS: &str = "rullst.webhook.events.v1";
pub(super) const GROUP: &str = "rullst.webhook.receiver.v1";
const CONTROL: &str = "rullst.webhook.control.v1";

/// Private encrypted SQLite outbox for one immutable destination and namespace.
/// Independent processes may share the same local file. Network filesystems and
/// application-domain transaction atomicity are not provided by this profile.
#[derive(Clone)]
pub struct WebhookOutbox<C = SystemClock> {
    pub(super) broker: SqliteBroker<C>,
    pub(super) config: WebhookConfig,
    pub(super) key: WebhookSigningKey,
    pub(super) clock: C,
}
impl<C: Clock> WebhookOutbox<C> {
    /// Opens/creates the durable outbox and binds its immutable destination/key.
    /// Signing credentials and encrypted-storage keys must be different secrets.
    /// Each attempt has the 10-second storage deadline; an attempt whose
    /// deadline expires is tried again, three attempts in total.
    pub async fn open(
        database_url: impl Into<String>,
        config: WebhookConfig,
        key: WebhookSigningKey,
        storage: MessagingKeyring,
        clock: C,
    ) -> Result<Self> {
        Self::open_within(database_url.into(), config, key, storage, clock, DEADLINE).await
    }
    /// [`open`](Self::open) with `deadline` for each attempt, so that a test
    /// can hold a lock past it quickly.
    pub(super) async fn open_within(
        database_url: String,
        config: WebhookConfig,
        key: WebhookSigningKey,
        storage: MessagingKeyring,
        clock: C,
        deadline: Duration,
    ) -> Result<Self> {
        if config.production && key.offline {
            return Err(WebhookError::Configuration);
        }
        now(&clock)?;
        let storage = Arc::new(storage);
        crate::establish::retry(
            || {
                bounded_by(
                    deadline,
                    Self::establish(
                        database_url.clone(),
                        config.clone(),
                        key.clone(),
                        Arc::clone(&storage),
                        clock.clone(),
                    ),
                )
            },
            |error| *error == WebhookError::Timeout,
        )
        .await
    }
    /// One attempt of `open`: a new pool that no other task uses yet, and
    /// idempotent steps, so an expired attempt can be dropped and tried again.
    async fn establish(
        database_url: String,
        config: WebhookConfig,
        key: WebhookSigningKey,
        storage: Arc<MessagingKeyring>,
        clock: C,
    ) -> Result<Self> {
        let limits = BrokerConfig::try_new(config.namespace())
            .and_then(|c| c.with_limits(config.retained + 1, 1, 10, MAX_BODY))
            .map_err(map)?;
        let broker =
            SqliteBroker::connect_webhook_store(database_url, limits, storage, clock.clone())
                .await
                .map_err(map_open)?;
        let setup = async {
            let control = PublishRequest::try_new(
                CONTROL,
                "webhook.configuration",
                "immutable-v1",
                config.binding(&key)?,
            )
            .map_err(map)?;
            broker.publish(control).await.map_err(map_open)?;
            // Keep the control record under the primary key so an earlier
            // storage key can be retired once events are drained.
            broker.reseal_webhook_control(CONTROL).await.map_err(map)?;
            broker
                .subscribe(
                    SubscriptionRequest::try_new(EVENTS, GROUP, StartPosition::Earliest)
                        .map_err(map)?,
                )
                .await
                .map_err(map)?;
            Ok(())
        }
        .await;
        if let Err(error) = setup {
            broker.close().await;
            return Err(error);
        }
        Ok(Self {
            broker,
            config,
            key,
            clock,
        })
    }
    /// Publishes exact JSON bytes under a caller-owned idempotency key.
    /// Reusing a retained key with different kind/body fails atomically.
    pub async fn enqueue(
        &self,
        event_key: impl Into<String>,
        kind: impl Into<String>,
        body: impl Into<Vec<u8>>,
    ) -> Result<PublishReceipt> {
        let event_key = IdempotencyKey::try_new(event_key).map_err(map)?;
        let body = body.into();
        if body.len() > MAX_BODY || serde_json::from_slice::<serde_json::Value>(&body).is_err() {
            return Err(WebhookError::InvalidInput("bounded JSON body"));
        }
        now(&self.clock)?;
        let key = self
            .key
            .event_tag(self.config.namespace(), event_key.as_str())?;
        let request = PublishRequest::try_new(EVENTS, kind, key, body)
            .and_then(|r| r.with_content_type("application/json"))
            .map_err(map)?;
        bounded(async { self.broker.publish(request).await.map_err(map) }).await
    }
    /// Permanently fences unpublished delivery. In-flight receiver side effects cannot be recalled.
    pub async fn cancel(&self, delivery_id: impl Into<String>) -> Result<()> {
        let id = MessageId::from_stored(delivery_id.into()).map_err(map)?;
        now(&self.clock)?;
        bounded(async {
            self.broker
                .cancel_webhook(id.as_str(), EVENTS, GROUP)
                .await
                .map_err(map)
        })
        .await
    }
    /// Starts a new explicit operator attempt budget within the original delivery window.
    /// Preserves the receiver's stable ID and never revives cancellation or acknowledgement.
    pub async fn retry_failed(&self, delivery_id: impl Into<String>) -> Result<()> {
        let id = MessageId::from_stored(delivery_id.into()).map_err(map)?;
        now(&self.clock)?;
        bounded(async {
            self.broker
                .retry_webhook_failure(id.as_str(), EVENTS, GROUP, self.config.window_ms)
                .await
                .map_err(map)
        })
        .await
    }
    /// Whether [`Self::retry_failed`] would accept this delivery now: it is
    /// dead-lettered, not cancelled, and its delivery window (counted from
    /// publication, [`WebhookConfig::with_delivery_window`]) has not ended by
    /// this outbox's clock. A clock error answers `false`. Since 13.1.
    pub fn can_retry(&self, record: &WebhookDeliveryRecord) -> bool {
        let published = record.published_at_ms();
        record.can_retry()
            && now(&self.clock).is_ok_and(|now| {
                published
                    .checked_add(self.config.window_ms)
                    .is_some_and(|end| published <= now && now < end)
            })
    }
    /// Returns the immutable namespace bound to this outbox.
    pub fn namespace(&self) -> &str {
        self.config.namespace()
    }
    /// Summarizes delivery counts by state without reading bodies, URLs or secrets.
    pub async fn delivery_summary(&self) -> Result<WebhookDeliverySummary> {
        bounded(async {
            self.broker
                .webhook_delivery_summary(EVENTS, GROUP)
                .await
                .map_err(map)
        })
        .await
    }
    /// Inspects at most 100 most recent deliveries without returning bodies, URLs or secrets.
    pub async fn recent_deliveries(&self, limit: usize) -> Result<Vec<WebhookDeliveryRecord>> {
        if !(1..=100).contains(&limit) {
            return Err(WebhookError::InvalidInput("delivery limit"));
        }
        bounded(async {
            self.broker
                .recent_webhook_deliveries(EVENTS, GROUP, limit as i64)
                .await
                .map_err(map)
        })
        .await
    }
    /// Inspect at most 100 terminal failures without returning bodies, URLs or secrets.
    pub async fn failed(&self, limit: usize) -> Result<Vec<WebhookFailure>> {
        let query = DeadLetterQuery::try_new(EVENTS, GROUP, limit).map_err(map)?;
        bounded(async {
            Ok(self
                .broker
                .dead_letters(query)
                .await
                .map_err(map)?
                .into_iter()
                .map(|item| WebhookFailure {
                    id: item.envelope().id().as_str().to_owned(),
                    kind: item.envelope().event_kind().as_str().to_owned(),
                    attempts: item.attempts(),
                    code: item.failure_code().as_str().to_owned(),
                    at: item.dead_lettered_at_ms(),
                })
                .collect())
        })
        .await
    }
    /// Removes at most 100 terminal events older than the creation cutoff, never the control record.
    /// The cutoff must precede now by at least the configured full delivery window.
    pub async fn purge_terminal(&self, created_before_ms: i64, limit: usize) -> Result<u64> {
        if !(1..=100).contains(&limit) {
            return Err(WebhookError::InvalidInput("purge limit"));
        }
        now(&self.clock)?;
        bounded(async {
            self.broker
                .purge_webhooks_before(
                    EVENTS,
                    GROUP,
                    created_before_ms,
                    self.config.window_ms,
                    limit as i64,
                )
                .await
                .map_err(map)
        })
        .await
    }
    pub async fn close(self) {
        self.broker.close().await;
    }
}
impl<C> std::fmt::Debug for WebhookOutbox<C> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("WebhookOutbox([REDACTED])")
    }
}
/// Opening compares the immutable configuration and the storage keyring with
/// persisted state, so a mismatch there is configuration drift rather than an
/// event conflict or a storage outage.
fn map_open(error: MessagingError) -> WebhookError {
    match error {
        MessagingError::IdempotencyConflict
        | MessagingError::StorageKeyUnavailable
        | MessagingError::StorageAuthenticationFailed => WebhookError::Configuration,
        other => map(other),
    }
}
pub(super) fn map(error: MessagingError) -> WebhookError {
    match error {
        MessagingError::Invalid { field, .. } => WebhookError::InvalidInput(field),
        MessagingError::IdempotencyConflict => WebhookError::Conflict,
        MessagingError::ConfigurationConflict => WebhookError::Configuration,
        MessagingError::CapacityExceeded { .. } => WebhookError::Capacity,
        MessagingError::ClockOutOfRange => WebhookError::Clock,
        MessagingError::LeaseExpired | MessagingError::LeaseNotFound => WebhookError::InvalidLease,
        _ => WebhookError::Storage,
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebhookFailure {
    id: String,
    kind: String,
    attempts: u32,
    code: String,
    at: i64,
}
impl WebhookFailure {
    pub fn delivery_id(&self) -> &str {
        &self.id
    }
    pub fn event_kind(&self) -> &str {
        &self.kind
    }
    pub fn attempts(&self) -> u32 {
        self.attempts
    }
    pub fn failure_code(&self) -> &str {
        &self.code
    }
    pub fn failed_at_ms(&self) -> i64 {
        self.at
    }
}

/// Lifecycle state of an outgoing webhook delivery.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum WebhookDeliveryState {
    /// Queued and waiting for its next dispatch window.
    Pending,
    /// Currently leased by a dispatch worker.
    InFlight,
    /// Acknowledged by the destination endpoint.
    Delivered,
    /// Exhausted its attempt budget and eligible for explicit operator retry
    /// within the original delivery window.
    DeadLettered,
    /// Permanently cancelled by an operator; never retried.
    Cancelled,
}

impl WebhookDeliveryState {
    /// Canonical lowercase label for UI badges and telemetry.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::InFlight => "in_flight",
            Self::Delivered => "delivered",
            Self::DeadLettered => "dead_lettered",
            Self::Cancelled => "cancelled",
        }
    }
}

/// Counts of outgoing webhook deliveries grouped by lifecycle state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct WebhookDeliverySummary {
    pending: u64,
    in_flight: u64,
    delivered: u64,
    dead_lettered: u64,
    cancelled: u64,
}

impl WebhookDeliverySummary {
    pub(crate) const fn new(
        pending: u64,
        in_flight: u64,
        delivered: u64,
        dead_lettered: u64,
        cancelled: u64,
    ) -> Self {
        Self {
            pending,
            in_flight,
            delivered,
            dead_lettered,
            cancelled,
        }
    }

    pub const fn pending(&self) -> u64 {
        self.pending
    }

    pub const fn in_flight(&self) -> u64 {
        self.in_flight
    }

    pub const fn delivered(&self) -> u64 {
        self.delivered
    }

    pub const fn dead_lettered(&self) -> u64 {
        self.dead_lettered
    }

    pub const fn cancelled(&self) -> u64 {
        self.cancelled
    }

    pub const fn total(&self) -> u64 {
        self.pending
            .saturating_add(self.in_flight)
            .saturating_add(self.delivered)
            .saturating_add(self.dead_lettered)
            .saturating_add(self.cancelled)
    }
}

/// Minimized metadata for one outgoing webhook delivery (never includes
/// payload bytes, destination URLs, or signing credentials).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct WebhookDeliveryRecord {
    delivery_id: String,
    event_kind: String,
    state: WebhookDeliveryState,
    attempts: u32,
    published_at_ms: i64,
    failure_code: Option<String>,
    failed_at_ms: Option<i64>,
}

impl WebhookDeliveryRecord {
    pub(crate) fn new(
        delivery_id: String,
        event_kind: String,
        state: WebhookDeliveryState,
        attempts: u32,
        published_at_ms: i64,
        failure_code: Option<String>,
        failed_at_ms: Option<i64>,
    ) -> Self {
        Self {
            delivery_id,
            event_kind,
            state,
            attempts,
            published_at_ms,
            failure_code,
            failed_at_ms,
        }
    }

    pub fn delivery_id(&self) -> &str {
        &self.delivery_id
    }

    pub fn event_kind(&self) -> &str {
        &self.event_kind
    }

    pub const fn state(&self) -> WebhookDeliveryState {
        self.state
    }

    pub const fn attempts(&self) -> u32 {
        self.attempts
    }

    pub const fn published_at_ms(&self) -> i64 {
        self.published_at_ms
    }

    pub fn failure_code(&self) -> Option<&str> {
        self.failure_code.as_deref()
    }

    pub const fn failed_at_ms(&self) -> Option<i64> {
        self.failed_at_ms
    }

    /// Whether an operator may trigger [`WebhookOutbox::retry_failed`] for this
    /// delivery (dead-lettered and not permanently cancelled). The outbox also
    /// refuses a delivery whose window has ended, which
    /// [`WebhookOutbox::can_retry`] checks as well.
    pub const fn can_retry(&self) -> bool {
        matches!(self.state, WebhookDeliveryState::DeadLettered)
    }
}
