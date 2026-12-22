# Rullst Messaging

`rullst-messaging` defines bounded, broker-neutral messaging contracts for
Rullst applications. It provides a deterministic in-memory broker and an
opt-in durable SQLite adapter. The opt-in `redis-streams` feature (v13) adds
a standalone Redis transport with Rullst-owned delivery indexes, tested in CI
against a disposable Redis server (authentication, TLS and restart included);
no hosted Redis service is tested.

**Maturity: Extension** ([tiers](https://rullst.github.io/Rullst/book/maturity.html)).

## Installation

```bash
cargo add rullst-messaging
```

The in-memory broker needs no feature. The optional parts, each described
below, are the Cargo features `sqlite`, `orm-outbox`, `redis-streams`,
`schedules-postgres` and `webhooks` (which enables `sqlite`). In a Rullst
application, enable `messaging` on `rullst` (the crate is then
`rullst::messaging`), or `messaging-sqlite`, `messaging-orm-outbox`,
`messaging-redis`, `messaging-schedules-postgres` or `messaging-webhooks`.

## Implemented boundary

- versioned `rullst.messaging.v1` envelopes;
- bounded topics, consumer groups, metadata, payloads, batches, leases, and
  retry delays;
- topic-scoped idempotent publishing with conflict detection;
- at-least-once consumer-group delivery and fan-out between groups;
- expiring, single-use acknowledgement leases;
- bounded retry, automatic/manual dead-lettering, and explicit terminal purge;
- injectable clock and a reusable static-dispatch contract suite;
- redacted debug output and low-cardinality tracing;
- a canonical bounded v1 envelope wire codec with a fixed compatibility
  fixture, strict version rejection, and fail-closed decoding;
- validated W3C `traceparent` plus a conservative `tracestate` subset, carried
  only through those two allowlisted headers without arbitrary baggage;
- opt-in SQLite durability for publications, group cursors, leases, retries,
  dead letters, acknowledgements, idempotency and explicit purge.

The in-memory driver is process-local and not durable. It does not claim
Kafka, RabbitMQ, Redis Streams, NATS/JetStream, SQS/SNS, Google Pub/Sub, or
Pulsar protocol compatibility.

`WireEnvelopeCodec` is an envelope interoperability primitive, not a remote
transport. It does not establish a connection, persist the caller's publish
idempotency key, map broker-specific acknowledgements, or certify any named
broker. Applications also own trace sampling, export, retention and
tenant-aware correlation policy.

## Optional Redis Streams profile

The optional remote profile is documented separately in the
[Redis messaging contract](https://github.com/Rullst/Rullst/blob/main/docs/src/redis-messaging.md).
It uses verified TLS, exact replay, server-time lease fencing, bounded retry/DLQ,
explicit provisioning and partial-write quarantine. It does not implement native
`XREADGROUP` interoperability, replication/failover, automatic repair or at-rest
encryption. The crate feature is `redis-streams` (`RedisBroker`); the facade
feature is `messaging-redis`. Local tests use a disposable
Redis service, including actual restart, TLS failures and an ORM outbox journey.

## Durable local profile

Enable `features = ["sqlite"]` on `rullst-messaging`, or
`features = ["messaging-sqlite"]` on the umbrella `rullst` crate:

```rust,no_run
use rullst_messaging::{BrokerConfig, SqliteBroker};

# async fn durable() -> Result<(), rullst_messaging::MessagingError> {
let config = BrokerConfig::try_new("checkout")?;
let broker = SqliteBroker::connect("sqlite://storage/messages.sqlite", config).await?;
# let _ = broker;
# Ok(())
# }
```

The adapter uses a fixed schema and `BEGIN IMMEDIATE` for mutations, so separate
instances sharing a file serialize publication and claims. The URL must name a
file: in-memory databases in any spelling (`:memory:` with or without a query
string, `mode=memory`, SQLite `file:` URIs carrying parameters) and `vfs` or
`immutable` overrides, which can keep data in RAM or disable locking, are
rejected. Cancellation-safe
SQLx transaction ownership rolls back unfinished writes before a pool
connection is reused. Reopening the same namespace requires the exact
persisted limits. SQLite commits survive process
restart; expired leases are requeued or dead-lettered on the next operation.
Malformed persisted envelopes fail closed. `connect` selects an immutable
plaintext-v1 profile. For protected message contents, start a namespace with
the explicit AES-256-GCM profile:

```rust,no_run
use rullst_messaging::{
    BrokerConfig, MessagingKeyring, MessagingStorageKey, SqliteBroker,
};

# async fn encrypted(key_bytes: [u8; 32]) -> Result<(), rullst_messaging::MessagingError> {
let primary = MessagingStorageKey::try_new("messages-2026-09", key_bytes)?;
let keyring = MessagingKeyring::new(primary);
let broker = SqliteBroker::connect_encrypted(
    "sqlite://storage/messages.sqlite",
    BrokerConfig::try_new("checkout")?,
    keyring,
).await?;
# let _ = broker;
# Ok(())
# }
```

This profile encrypts and authenticates header values plus payload bytes with a
fresh AES-256-GCM nonce. AAD binds namespace, topic, sequence, message ID,
event/content type, publication timestamp and rotation key ID. Topic, message
and event metadata, timestamps, idempotency keys, fingerprints, key IDs and
delivery state remain visible. It is content encryption, not full-database or
metadata encryption.

The first key encrypts new records; add at most seven prior decryption keys with
`with_decryption_key`. Startup rejects a missing/wrong key, tampered profile or
removal of a prior key while any retained record still references it; it opens
one retained record per referenced key ID, so a prior key with the right ID but
wrong bytes fails at startup instead of blocking later receives. Rotation
does not rewrite old messages: ACK and purge them under the complete keyring
before retiring that key. Processes that share one SQLite file need a two-step
rollout of a new key: deploy it to every process as a decryption key first,
then make it the primary. A running process without the primary key fails
`receive` (and `WebhookOutbox::dispatch_next`) while a record sealed with that
key is among its next due messages. Plaintext and encrypted profiles never mix silently;
migration requires an explicit new namespace/database and application-owned
republishing. Key custody, file permissions, protected backups, rollback
detection, retention, disk operations and tenant/topic authorization remain
deployment/application duties.

## Transactional outbox relay

Enable `orm-outbox` directly, or `messaging-orm-outbox` on `rullst`, to bridge
the existing relational `rullst-orm::Outbox` to any concrete `MessageBroker`.
The application first commits its domain mutation and outbox row in one ORM
transaction. A supervised worker claims that row and passes it to an
`OrmOutboxRelay` bound to one exact stream and broker topic.

`publish_claim` validates the claim and publishes its JSON. The broker
idempotency key is the lowercase hex SHA-256 of the stream name, followed by
`/` and the outbox `event_key`: the ORM makes event keys unique only within a stream, while a
broker deduplicates per topic, so relays of different streams can share one
topic without suppressing or conflicting with each other's events.
`relay_and_ack` then acknowledges the
exact ORM lease. These are necessarily two operations: if the process stops
after publication, the lease expires and a later claim republishes the same
content. The broker returns the original message as an exact replay, after
which the new claim can be acknowledged. The executable integration test
proves this crash window produces one broker message.

The relay does not turn a relational and remote system into one atomic
transaction. Worker supervision, retry/dead-letter policy, outbox cleanup,
topic/tenant authorization and destination-side idempotency remain application
responsibilities. Outbox payload, event/idempotency keys and claim tokens are
redacted from claim/relay diagnostics.

## Example

```rust
use rullst_messaging::{
    BrokerConfig, InMemoryBroker, MessageBroker, PublishRequest, ReceiveRequest,
    StartPosition, SubscriptionRequest,
};
use std::time::Duration;

# async fn example() -> Result<(), rullst_messaging::MessagingError> {
let broker = InMemoryBroker::new(BrokerConfig::try_new("checkout")?);
broker
    .subscribe(SubscriptionRequest::try_new(
        "orders",
        "email-workers",
        StartPosition::Earliest,
    )?)
    .await?;

let receipt = broker
    .publish(PublishRequest::try_new(
        "orders",
        "order.created",
        "order/42/v1",
        br#"{"order_id":42}"#.to_vec(),
    )?)
    .await?;

let deliveries = broker
    .receive(ReceiveRequest::try_new(
        "orders",
        "email-workers",
        "worker-1",
        10,
        Duration::from_secs(30),
    )?)
    .await?;
for delivery in deliveries {
    // Make the external effect idempotent with delivery.envelope().id().
    broker.ack(delivery.ack_token()).await?;
}

assert!(!receipt.is_duplicate());
# Ok(())
# }
```

## Delivery semantics

Delivery is **at least once**, not exactly once. A consumer can complete an
external side effect and stop before acknowledging its lease. The application
must deduplicate side effects using the stable envelope ID or an application
key at the destination boundary.

An exact publish replay returns the original message ID. Reusing the same
topic/idempotency key with different content fails closed. Explicit terminal
purge removes both the retained message and its idempotency
record, so retention policy must be chosen deliberately: a later publication
with the same key, such as an outbox event reclaimed after a failed ORM
acknowledgement, is a new message with a new envelope ID. Purge only after a
period longer than the relay's claim lease plus its retry horizon, and
deduplicate relayed events on a key their payload carries.

By default the limits count messages, not bytes: the in-memory and SQLite
brokers hold up to retained messages × payload limit (about 10 GiB with the
defaults), and a `receive` returns up to 100 messages with no byte cap. Since
13.1, `BrokerConfig::with_retained_byte_limit` and `with_receive_byte_limit`
add opt-in byte ceilings: a publication that would exceed the retained bytes
fails with `CapacityExceeded`, and a batch stops before the message that would
exceed its byte ceiling (it always carries at least one message). Encrypted
SQLite storage counts each sealed record, which with its headers and encryption
overhead takes up to 16,650 bytes more than its payload, so `connect_encrypted`
refuses a retained ceiling too small for one record of the payload limit. The
Redis adapter refuses both ceilings, because the live adapter has fixed
ceilings of its own (64 MiB retained, 4 MiB per response); its `mock_*` broker
has none.

The retained-message limit counts every topic of the namespace, and a message
is terminal only when every group registered on its topic has finished it, so
a group that nothing consumes keeps its topic's messages from being purged;
once the limit is reached, `publish` fails with `CapacityExceeded` for every
topic. Keep a consumer draining every registered group, or remove a group you
no longer need with `MessageAdmin::retire_group` (13.1). Retiring drops the
group's pending, in-flight and dead-letter state and frees its subscription
slot; `purge_terminal` can then remove the messages it held back. A topic with
no group is never purged: after retiring its last group, register a group with
`StartPosition::Latest` to make the earlier messages terminal.

See the [crate roadmap](https://github.com/Rullst/Rullst/blob/main/rullst-messaging/ROADMAP.md) and the
[brokered messaging tutorial](https://github.com/Rullst/Rullst/blob/main/docs/src/tutorials/49-brokered-messaging.md).

## Recurring publications (v13)

The optional `schedules-postgres` feature adds an encrypted PostgreSQL occurrence
outbox, UTC calendar definitions, bounded catch-up/coalescing, fenced leases,
cancellation, retry and terminal retention. It relays into `MessageBroker`;
Core's process-local scheduler remains independent. Facade consumers select
`messaging-schedules-postgres`. This feature alone enables neither SQLite nor ORM.

See the [recurring-publication guide](https://github.com/Rullst/Rullst/blob/main/docs/src/recurring-publications.md)
for clock/calendar semantics, runtime roles, host authorization and at-least-once
boundaries. Its PostgreSQL storage is tested in CI against a disposable
PostgreSQL server.

## Outgoing webhooks (v13)

The optional `webhooks` feature composes the encrypted SQLite broker with one
immutable approved HTTPS destination, HMAC-SHA256 sender/receiver contracts,
DNS/address checks pinned to the connection, bounded retry/dead-letter state,
cancellation and terminal retention. Independent processes share one local file;
remote/multi-host webhook state is outside this profile. Facade consumers select
`messaging-webhooks`; no default Messaging dependency changes.

The [outgoing-webhook guide](https://github.com/Rullst/Rullst/blob/main/docs/src/outgoing-webhooks.md)
documents host authorization, receiver replay protection, storage custody and
protocol details. Its tests run owned local HTTP/TLS receivers and process
restarts; no third-party receiver is tested.

## Reporting problems

If this crate does not behave as documented, open an issue at
<https://github.com/Rullst/Rullst/issues/new/choose> with the Rullst version,
enabled features, platform and a minimal reproduction, without secrets or
private data. Report security vulnerabilities privately as described in
[`SECURITY.md`](https://github.com/Rullst/Rullst/blob/main/SECURITY.md),
never in a public issue.
