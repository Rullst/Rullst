# Rullst Nexus

`rullst-nexus` is a server-rendered administrative panel for models that
implement `NexusModel`, either manually or through `#[derive(Nexus)]`. The
derive infers primitive widgets and accepts explicit semantic metadata such as
`kind = "textarea"` and `kind = "enum", options = "draft, published"`. Nexus provides registered-model CRUD, search, pagination, semantically validated form
widgets, bounded selected-record delete/deactivate actions, telemetry, a
security view, an optional outgoing webhooks delivery panel (the `webhooks`
feature of `rullst-nexus`, `nexus-webhooks` on the `rullst` facade: live
delivery counts and one-click dead-letter retry for registered
`rullst_messaging::webhooks::WebhookOutbox` instances without exposing
payloads, URLs or signing keys) and an optional AI query page (the `ai` feature of
`rullst-nexus`, `nexus-ai` on the `rullst` facade; see
[AI assistant](../4-rullst-nexus.md#ai-assistant)). The current interface uses
server-side HTML and HTMX; client-side components,
drag-and-drop media management and automatic relationship discovery described by
older documentation were not implemented. They remain worthwhile separate
features, but must not be presented as current behavior.

## Build a protected panel

Nexus fails closed: `try_build()` requires an explicit validated access policy.
The generated-app helper permits credential-free access only in debug builds and
only for a loopback peer proven by Axum `ConnectInfo`, refusing requests with a
forwarding header or over HTTP/1.0 and applications that run as staging or
production. That check still trusts the TCP peer: a forwarder on the same
machine that adds no forwarding header and speaks HTTP/1.1 makes every client
it forwards a loopback peer, so deploy release builds only. Release builds require
`NEXUS_ADMIN_USERNAME` and a unique `NEXUS_ADMIN_PASSWORD` of at least 16
characters, each read from the process environment or else the working
directory's `.env` (never loaded into the process environment). A malformed or
unreadable `.env` fails with `NexusBuildError::InvalidDotenv`.

```rust
use rullst_nexus::{Nexus, NexusAuthPolicy};

# fn build() -> Result<rullst::web::axum::Router, Box<dyn std::error::Error>> {
let access = NexusAuthPolicy::local_development_or_basic_from_env()?;
let nexus = Nexus::new()
    .with_auth_policy(access)
    .with_brand("Application Admin")
    // .register::<User>()
    .try_build()?;

let app = rullst::web::axum::Router::new().nest("/nexus", nexus);
# Ok(app)
# }
```

That is the plain-Axum form. On a `rullst::Router`, as in the generated
starters, mount it with `.nest_axum("/nexus", nexus)`: `rullst::Router::nest`
accepts only another `rullst::Router`, and there is no `with_state` (pass
shared state with `.layer(Extension(state))`). A release build without the
credentials makes `local_development_or_basic_from_env()` return
`NexusBuildError::MissingCredential`; the
[Nexus guide](../4-rullst-nexus.md#serving-the-application-without-nexus)
shows how to start the application without Nexus in that case.

An application with its own login can instead select
`NexusAuthPolicy::application(authorizer)`: its `NexusAuthorizer` sees each
request and answers `Allow` (with the audit actor ID), `SignIn` (redirect to
the login page, or `401` with `HX-Redirect` for fragments and mutations),
`Deny` (`403`) or an error (`503`). The SaaS starter and the LMS example use it, through
`local_development_or_application`, for signed-in users whose `users.is_admin`
is true; see
[Using the application's sign-in](../4-rullst-nexus.md#using-the-applications-sign-in).

The serving boundary must preserve the socket address, for example with Axum's
`into_make_service_with_connect_info::<SocketAddr>()`. Basic Auth additionally
requires the application-owned `NexusVerifiedTls` capability inserted only after
validating a trusted TLS terminator, or an HTTPS report accepted by Core's
`TrustedProxyLayer` from a listed proxy network with `trust_forwarded_proto`
enabled. The same layer (`Server::trusted_proxies`) gives each client behind the
proxy its own lockout bucket. Never derive either from an untrusted forwarded
header.

`NexusAuthPolicy::protect_router` can apply the same administrator boundary to
application-owned operational routes, for example a whole back office: its
dashboard and its mutations.

## Outgoing webhooks panel

With the `nexus-webhooks` facade feature (`webhooks` on `rullst-nexus`), pass
each outbox the application opened with `WebhookOutbox::open` (see
[outgoing webhooks](../outgoing-webhooks.md)) to `with_webhook_outbox`, under a
name of 1 to 64 lowercase ASCII letters, digits, `-` or `_` (at most 16
outboxes; an invalid or repeated name makes `try_build` return
`NexusBuildError::InvalidWebhookOutbox`). `/nexus/webhooks` then shows its delivery counts and recent
deliveries and retries a dead-lettered delivery, without payloads, destination
URLs or signing keys. Without the feature, `/nexus/webhooks` answers `404`
naming it.

The panel follows the request's trusted Core `TenantContext`. An outbox
registered with `with_tenant_webhook_outbox(name, tenant_id, outbox)` holds one
tenant's deliveries: only a request whose `TenantContext` names exactly that
tenant sees it and may retry its dead letters, and any other request is
answered as if it did not exist (`404` on retry). An outbox registered with
`with_webhook_outbox` belongs to no tenant and is shown only to requests with
neither a `TenantContext` nor a `TenantMembership`; a request with a
membership but no selected tenant sees no outbox. An invalid tenant identifier makes `try_build`
return `NexusBuildError::InvalidWebhookOutbox`, and the 16-outbox limit
counts both kinds, so a deployment with more tenants serves the panel per
tenant group. Retry is offered only for a dead letter still inside its
delivery window (`WebhookConfig::with_delivery_window`, 24 hours from
publication by default, `WebhookOutbox::can_retry`), and the outbox refuses a
retry past it with `409`.

```rust
# #[cfg(feature = "nexus-webhooks")]
# fn build(outbox: rullst::messaging::webhooks::WebhookOutbox)
#     -> Result<rullst::web::axum::Router, Box<dyn std::error::Error>> {
use rullst_nexus::{Nexus, NexusAuthPolicy};

let nexus = Nexus::new()
    .with_auth_policy(NexusAuthPolicy::local_development_or_basic_from_env()?)
    .with_tenant_webhook_outbox("school-webhooks", "school-42", outbox)
    .try_build()?;
# Ok(nexus)
# }
```

## Capability boundary

- Implemented: explicit model registration and a compile-tested derive;
  server-rendered tables/forms;
  bounded/validated registry metadata; parameterized and allowlisted SQL
  identifiers; bound record values; server-side pair/byte limits and semantic
  validation for Boolean, enum, JSON, number, date, e-mail and HTTP(S) URL
  fields; CRUD, search, pagination, sort and batch operations, also for
  composite primary keys; typed date/time writes that native date/time columns
  accept; CSRF middleware; fail-closed loopback/Basic access and per-request
  access through the application's own sign-in; bounded Basic Auth failure throttling;
  opt-in exact text-column tenant scope across every built-in model read and
  mutation, derived only from a trusted Core `TenantContext` (the webhooks panel
  scopes whole outboxes, not single deliveries, and a key entered on create
  shares one space across tenants: see
  [tenant-scoped administration](../4-rullst-nexus.md#tenant-scoped-administration)); and opt-in
  transaction-coupled minimized mutation audit with a fixed cross-database
  schema and bounded export API.
- Batch boundary: at most 1,000 explicitly selected IDs; deactivation is
  available only for a writable Boolean `is_active` or `active` field. The
  audit records a batch as one row with its count, or, with
  `Nexus::with_required_record_audit` (since 13.1.0-rc.2), as one row with the
  key of each record it matched, a record that was already inactive included.
  Such a batch is refused (`400`, nothing changed) when a key is longer than
  256 bytes, starts or ends with a space, or contains a control character,
  because the audit cannot hold it. The row has the key as submitted: where
  the database compares text without case, that can differ from the stored
  spelling. The keys stay in `rullst_nexus_audits` after a deletion, so a
  table keyed by personal data, such as an e-mail address, leaves it there;
  prefer an opaque key.
- Application responsibility: identity, tenant membership and domain policy;
  model/field authorization for global models and custom routes; database
  privileges; trusted proxy and TLS configuration; secret rotation; immutable
  external audit delivery, retention and backup; schema/type compatibility
  (on PostgreSQL Nexus casts number, relation, Boolean, date and time writes,
  but editable JSON and enums need text columns); and ownership rules beyond
  the explicit tenant column. The built-in audit
  table is transaction-coupled in the same database, not append-only or
  tamper-evident, and records committed mutations rather than rejected
  attempts. Multiline intent and
  variants from an unrelated Rust enum require explicit `#[nexus]` metadata;
  the struct derive does not invent them.
- Not implemented: a generic `NexusLayer`, automatic ORM schema reflection,
  automatic `HasMany`/`BelongsTo` widgets, full rich-media management and a
  shared-production authentication service. These ideas may be implemented when
  they have typed contracts and proportional tests.

For a complete model example and the local/release access flow, see
[Rullst Nexus: Explicit Admin CMS](../4-rullst-nexus.md).
