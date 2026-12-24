# 49. Bounded Brokered Messaging

> [!IMPORTANT]
> Dependency examples target `13.1.0-rc.2`; the v12 line reached end of life
> on 16 October 2026 (see the [release record](../v12.md)). Commit Cargo.lock
> for reproducible builds. Use path dependencies only when intentionally
> testing checkout-local changes.

This tutorial starts with `rullst-messaging`'s deterministic in-memory broker
and then switches the same trait contract to the durable local SQLite adapter.
Remote broker protocols remain separate adapters.

## 1. Enable the umbrella feature

```toml
[dependencies]
rullst = { version = "=13.1.0-rc.2", features = ["messaging"] }
```

Use `messaging-sqlite` instead of `messaging` for durable local state. A direct
dependency uses `rullst-messaging = { version = "=13.1.0-rc.2", features =
["sqlite"] }`.

## 2. Create a bounded broker

```rust
use rullst::messaging::{BrokerConfig, InMemoryBroker};

# fn create_broker() -> Result<(), rullst::messaging::MessagingError> {
let config = BrokerConfig::try_new("billing")?
    .with_limits(
        10_000,        // retained messages
        128,           // consumer-group subscriptions
        5,             // delivery attempts
        1024 * 1024,   // payload bytes
    )?;
let broker = InMemoryBroker::new(config);
# let _ = broker;
# Ok(())
# }
```

The limits and their hard ceilings count messages, not bytes. The in-memory
broker can hold up to retained messages × payload limit: about 10 GiB with the
defaults (10,000 × 1 MiB) and far more at the ceilings (100,000 × 16 MiB), and
a `receive` returns up to 100 messages with no byte cap. Choose the two numbers
together for the memory the process may use, or, since 13.1, add byte ceilings:

```rust
use rullst::messaging::BrokerConfig;

# fn byte_limits() -> Result<(), rullst::messaging::MessagingError> {
let config = BrokerConfig::try_new("billing")?
    .with_retained_byte_limit(256 * 1024 * 1024)? // payload bytes retained
    .with_receive_byte_limit(4 * 1024 * 1024)?; // payload bytes per batch
# let _ = config;
# Ok(())
# }
```

A publication that would take the retained bytes above the first ceiling fails
with `CapacityExceeded`, and a batch stops before the message that would take
it above the second (it always carries at least one message, so a larger
payload is still delivered on its own). `SqliteBroker` counts its stored
payload column, which with encryption also holds the sealed headers, nonce and
tag, so with encryption the retained ceiling must also hold one record of the
payload limit with its headers and encryption overhead. Neither ceiling is
persisted: each process enforces its own. The live Redis adapter has fixed byte
ceilings of its own (64 MiB retained, 4 MiB per batch) and refuses these
settings; a `RedisBroker` built with `mock_*` credentials applies no byte
budget.

Capacity exhaustion fails closed until terminal messages are explicitly
purged. The retained-message limit counts every topic of the namespace, and a
message is terminal only when every consumer group registered on its topic has
finished it. A group that no consumer reads any more (a retired service, a
mistyped name) keeps every later message of its topic from becoming terminal,
and once the limit is reached `publish` fails with `CapacityExceeded` for every
topic of the namespace. Keep a consumer draining each group you need, and
remove one you no longer need:

```rust
use rullst::messaging::{InMemoryBroker, MessageAdmin, PurgeRequest, RetireGroupRequest};

# async fn retire(broker: &InMemoryBroker) -> Result<(), rullst::messaging::MessagingError> {
let receipt = broker
    .retire_group(RetireGroupRequest::try_new("invoices", "legacy-mailer")?)
    .await?;
println!("{} unfinished messages abandoned", receipt.unfinished());
broker
    .purge_terminal(PurgeRequest::try_new("invoices", 1_000)?)
    .await?;
# Ok(())
# }
```

`retire_group` (13.1) removes the group with its pending, in-flight and
dead-letter state, so list its dead letters first if you need them. Its
outstanding acknowledgement tokens answer `LeaseNotFound`, its subscription
slot is free again, and the messages it held back become terminal once the
topic's other groups have finished them. Retiring an unknown group returns a
receipt whose `was_retired()` is `false`. A topic with no group is never
purged, so after retiring a topic's last group, register a group with
`StartPosition::Latest` to make the earlier messages terminal. Subscribing a
retired name again creates a new group from its own start position.

### Persist the same contract locally

```rust,no_run
use rullst::messaging::{BrokerConfig, SqliteBroker};

# async fn open() -> Result<(), rullst::messaging::MessagingError> {
let config = BrokerConfig::try_new("billing")?
    .with_limits(10_000, 128, 5, 1024 * 1024)?;
let broker = SqliteBroker::connect("sqlite://storage/messages.sqlite", config).await?;
# let _ = broker;
# Ok(())
# }
```

All mutations use serialized SQLite write transactions. A committed publish or
ACK survives restart, while an uncommitted operation rolls back. In-flight
leases also survive; after expiry the next broker operation requeues or
dead-letters them. Multiple processes may share one file and namespace, but
reopening it with different limits is rejected. This is local durability, not
network replication, automatic failover or exactly-once side effects.

### Protect header values and payloads

`SqliteBroker::connect` deliberately retains the compatible plaintext profile.
For a new namespace/database, load a 32-byte high-entropy key from a secret
manager and select the encrypted profile explicitly:

```rust,no_run
use rullst::messaging::{
    BrokerConfig, MessagingKeyring, MessagingStorageKey, SqliteBroker,
};

# async fn open_encrypted(
#     secret_manager_key: [u8; 32],
# ) -> Result<(), rullst::messaging::MessagingError> {
let primary = MessagingStorageKey::try_new("messages-2026-09", secret_manager_key)?;
let keyring = MessagingKeyring::new(primary);
let broker = SqliteBroker::connect_encrypted(
    "sqlite://storage/messages.sqlite",
    BrokerConfig::try_new("billing")?,
    keyring,
).await?;
# let _ = broker;
# Ok(())
# }
```

To rotate, put the new primary first and append the old decryption key:

```rust
use rullst::messaging::{MessagingKeyring, MessagingStorageKey};

# fn rotate(new_key: [u8; 32], old_key: [u8; 32])
#     -> Result<MessagingKeyring, rullst::messaging::MessagingError> {
let keys = MessagingKeyring::new(MessagingStorageKey::try_new(
    "messages-2026-10",
    new_key,
)?)
.with_decryption_key(MessagingStorageKey::try_new(
    "messages-2026-09",
    old_key,
)?)?;
# Ok(keys)
# }
```

New publications use the primary. Old records are not silently rewritten and
their keys remain mandatory until those messages become terminal and are
purged. When several processes share one SQLite file, roll a new key out in two
steps: first deploy it to every process as a decryption key, then make it the
primary. A running process that does not know the primary key cannot read the
records sealed with it, and its `receive` (and `WebhookOutbox::dispatch_next`)
fails while such a record is among its next due messages. Plaintext/encrypted profiles cannot be mixed or changed in place; move
through a new namespace/database with an application-reviewed republish
procedure. Passwords are not AES keys, and source literals are unsuitable for
production key custody.

The encrypted profile protects header values and payloads. Topic, event and
content type, message/key IDs, timestamps, idempotency key, fingerprint and
delivery state remain visible metadata. Protect the database file and backups,
control rollback, rehearse key recovery and authorize topic access separately.

## 3. Register a consumer group and publish

```rust
use rullst::messaging::{
    MessageBroker, PublishRequest, StartPosition, SubscriptionRequest, TraceContext,
};

# async fn example(
#     broker: &rullst::messaging::InMemoryBroker,
# ) -> Result<(), rullst::messaging::MessagingError> {
broker
    .subscribe(SubscriptionRequest::try_new(
        "invoices",
        "receipt-mailers",
        StartPosition::Earliest,
    )?)
    .await?;

let trace = TraceContext::try_with_state(
    "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01",
    "vendor=value",
)?;
let request = PublishRequest::try_new(
    "invoices",
    "invoice.paid",
    "invoice/2026-0042/paid/v1",
    br#"{"invoice_id":"2026-0042"}"#.to_vec(),
)?
.with_content_type("application/json")?
.with_trace_context(&trace)?;

let first = broker.publish(request.clone()).await?;
let replay = broker.publish(request).await?;
assert_eq!(first.id(), replay.id());
assert!(replay.is_duplicate());
# Ok(())
# }
```

Idempotency is scoped to the topic. The same topic/key with different content
returns `MessagingError::IdempotencyConflict`; it never silently overwrites the
original publication.

Only validated W3C version-00 `traceparent` and a conservative `tracestate`
subset are copied. `baggage` is deliberately excluded because arbitrary
application metadata may contain credentials or personal data. Sampling,
export, retention and tenant-aware correlation remain host responsibilities.

## 4. Receive, acknowledge, retry, or dead-letter

```rust
use rullst::messaging::{
    FailureCode, MessageBroker, ReceiveRequest, RetryDisposition,
};
use std::time::Duration;

# async fn consume(
#     broker: &rullst::messaging::InMemoryBroker,
# ) -> Result<(), rullst::messaging::MessagingError> {
let request = ReceiveRequest::try_new(
    "invoices",
    "receipt-mailers",
    "worker-1",
    10,
    Duration::from_secs(30),
)?;

for delivery in broker.receive(request).await? {
    let effect_succeeded = true;
    if effect_succeeded {
        broker.ack(delivery.ack_token()).await?;
    } else {
        let disposition = broker
            .retry(
                delivery.ack_token(),
                Duration::from_secs(15),
                FailureCode::try_new("mail.transient")?,
            )
            .await?;
        if disposition == RetryDisposition::DeadLettered {
            // Alert through an application-owned operational channel.
        }
    }
}
# Ok(())
# }
```

If an adapter needs a stable broker-neutral representation, encode the received
envelope explicitly:

```rust
use rullst::messaging::{BrokerConfig, MessageEnvelope, WireEnvelopeCodec};

# fn frame(
#     envelope: &MessageEnvelope,
# ) -> Result<(), rullst::messaging::MessagingError> {
let config = BrokerConfig::try_new("billing")?;
let bytes = WireEnvelopeCodec::encode(envelope, &config)?;
let decoded = WireEnvelopeCodec::decode(&bytes, &config)?;
assert_eq!(&decoded, envelope);
# Ok(())
# }
```

The v1 frame is canonical, bounded by `BrokerConfig`, namespace-bound and
rejects unknown versions, truncation, trailing bytes and non-canonical fields.
It carries an accepted envelope only. It does not retain the caller's publish
idempotency key, connect to a broker, or map remote ACK/retention semantics, so
it cannot be presented as a Kafka/NATS/RabbitMQ adapter by itself.

An ACK token is an opaque, single-use capability bound to one group and one
lease. Once it expires, the message is requeued or dead-lettered at the attempt
ceiling. Do not serialize tokens into logs or application records.

## 5. Design for at-least-once delivery

The consumer may complete the mail/payment/webhook effect and stop before the
ACK reaches the broker. Therefore:

1. use `delivery.envelope().id()` as a stable deduplication key;
2. claim that key transactionally in the side-effect system where possible;
3. ACK only after the effect is durably accepted;
4. treat retries and dead letters as normal operational states;
5. authorize topics and tenant scope in the host application.

The in-memory broker loses state on process exit. The SQLite adapter retains
state; its default profile is plaintext, while the explicit encrypted profile
protects header values and payloads but not routing/idempotency metadata. The
host owns key custody, file permissions, protected backup/restore, rollback
detection, retention, disk monitoring and topic/tenant authorization. A future
remote adapter is supported only after it
passes the shared contract plus its own protocol, restart, and fault matrix; an
adapter name alone is not durability evidence. The optional v13
[Redis Streams adapter](../redis-messaging.md) (`messaging-redis`) is such a
standalone transport, with explicit operational limits and Rullst-owned
delivery indexes, tested in CI against a disposable Redis server. Other
remote adapters remain future work.

## 6. Relay a relational outbox after commit

Enable `messaging-orm-outbox` on the umbrella crate together with the ORM
backend the application uses (`drivers-all` or one `strict-*` feature; the
relay feature enables `orm` but no SQL driver). Commit the domain mutation
and `rullst_orm::Outbox::enqueue` together as described in the
[transactional outbox tutorial](38-transactional-outbox.md). Then bind one
exact outbox stream to one broker topic:

```rust
use rullst::messaging::{
    InMemoryBroker, MessagingError, OrmOutboxRelay,
};

fn configure_relay(
    broker: InMemoryBroker,
) -> Result<OrmOutboxRelay<InMemoryBroker>, MessagingError> {
    OrmOutboxRelay::try_new("tenant-a", "domain-events", broker)
}
```

A supervised worker claims and relays one event:

```rust,no_run
use rullst::messaging::{InMemoryBroker, OrmOutboxRelay};
use rullst_orm::Outbox;

async fn relay_one(relay: &OrmOutboxRelay<InMemoryBroker>) {
    let claim = match Outbox::claim_next("tenant-a", "worker-a", 30, 8).await {
        Ok(Some(claim)) => claim,
        Ok(None) | Err(_) => return,
    };
    match relay.relay_and_ack(claim).await {
        Ok(receipt) if !receipt.outbox_acknowledged() => {
            // The lease expired; a later claim will replay the same event key.
        }
        Ok(_) => {}
        Err(error) => {
            // Record a secret-free operational failure and let the lease expire.
            let _accepted_before_ack_failure = error.accepted_publication();
        }
    }
}
```

The ordering is intentionally publish then ACK. A stop in between causes a new
ORM claim to publish the same event and content under the same broker
idempotency key; the broker returns its original ID as a duplicate. The v13
source derives that key from the stream and the event key (the lowercase hex
SHA-256 of the stream, `/`, then the event key), so relays of different streams
can share one topic. This is at-least-once relay with bounded idempotency, not
an atomic transaction across two systems. Keep the worker supervised and make
the final consumer idempotent too.

Start that worker after the ORM pool exists: `Server::run` opens the pool
while it starts, so a relay spawned before it gets "Orm is not initialized".
Call `Orm::init` in `main` first, as the
[outbox tutorial](38-transactional-outbox.md#3-claim-deliver-and-acknowledge)
shows; `Server` keeps the existing pool.
