# Rullst Mail 📬

> [!IMPORTANT]
> This page describes Rullst v13 (`13.1.0-rc.2`). The v12 line (`rullst-mail@12`) reached end of life on
> 16 October 2026; see the [release record](../v12.md). Use a path dependency only for checkout-local
> review. Items marked (v13) and other recent fixes are not in the published
> 12.1.x crates.

> **Vision preserved:** additional providers and air-gapped/zero-leak ambitions
> were not silently removed; see their status and recommendation in the
> [capability ledger](../capability-ledger.md#ai-and-mail).

`rullst-mail` is Rullst's transactional email and mailables engine. Official dispatch paths pass through a pre-flight pipeline for CRLF protection, recipient checks, content security scanning, and DLP sanitization before queueing or transport delivery.

---


## Delivery providers (v13)

Version 13 ships four delivery transports: **Resend**, **AWS SES**,
**SendPulse** and **SMTP**, plus the `log`, `memory` and offline `mock_*`
drivers for development and tests. The SendGrid, Postmark, Mailjet, Mailtrap
and Azure Communication Services transports were removed in 13.0 and remain in
the 12.x line. A `MAIL_DRIVER` or `[mail] driver` that names one of them fails
with `MailError::ConfigError` naming the driver, never falling back to another
driver, and `cargo rullst upgrade` reports their names as `V13-MAIL-REMOVED`;
see the [migration guide](../migration-v13.md#changes-from-the-published-1210-source)
row "Mail providers removed". Mail already queued by 12.x carries no provider
name and is delivered by the driver the upgraded worker is configured with.

Any other provider is an application-owned `MailDriver`:
[Writing your own mail transport](../mail-custom-transport.md) walks through a
complete offline example (`cargo run -p rullst-mail --example custom_transport`),
and [`examples/mail-postmark-driver`](https://github.com/Rullst/Rullst/tree/main/examples/mail-postmark-driver)
is a Postmark transport to copy, with its suppression webhook, checked offline
by the conformance kit. SendGrid, Mailjet and the other providers v13 removed
follow the [same shape](../mail-custom-transport.md#a-real-provider-postmark).

SendPulse shipped in 12.1.0. Set `MAIL_DRIVER=sendpulse` with
`SENDPULSE_API_KEY`; real delivery requires an explicit verified sender. The
[crate guide](https://github.com/Rullst/Rullst/tree/main/rullst-mail#sendpulse)
details authentication, attachment/inline limits, tracking configuration,
unsubscribe headers and at-least-once retries. No extra feature is needed beyond
Mail. Provider acceptance still requires the configured account/domain.

No automated test runs against a live mail account. The maintainer ran two of
the drivers by hand on 22 December 2026, and every accepted message arrived:

- **SendPulse**, on its demo plan, which sends from SendPulse's own test address:
  a plain message with an HTML part and one with an attachment and a Reply-To.
  A wrong key was refused. A sender on an own domain was not tried.
- **Resend**: a plain message, one with an attachment and an unsubscribe link,
  one scheduled two minutes ahead, and one delivery ID sent twice, which arrived
  once. A second ID sent twice at the same time also arrived once, with the
  retry for that case added after 13.1.0-rc.1. A used ID with other contents and
  a wrong key were refused.

## 12.1: welcome and password recovery

The [12.1 account-mail guide](../account-mail-v12-1.md) documents the opt-in
PostgreSQL/SQLite account transaction, durable delivery bridge, action-link fix,
localized lifecycle templates and signed feedback. These additions shipped in
12.1.0; its Azure Communication Services transport was removed in 13.0.
Existing applications must adopt the new store/worker explicitly.

## Shared suppression (v13)

Optional `postgres` (facade `mail-postgres`) adds `PostgresSuppressionStore`, a
recipient suppression and replay store shared by hosts using one PostgreSQL
database. Install the guard in every sending process and worker; it is not
enabled automatically. See the
[shared suppression contract](../shared-mail-suppression.md).

## ✨ Features

- **🛡️ Typed failures:** production delivery paths return `MailError`; malformed messages and provider configuration fail closed. CI and formal checks remain scoped evidence, not an absolute guarantee.
- **⚡ Delivery and Test Drivers:**
  - **Resend** (`ResendDriver`) — Native REST API with scheduled delivery & RFC 8058.
  - **SendPulse** (`SendPulseDriver`) — Native transactional REST adapter; see the section above.
  - **AWS SES v2** (`AwsSesDriver`, `aws-ses`) — official AWS SDK/SigV4 native transport with temporary/rotating credential support, plus offline fixture and an explicit legacy proxy boundary.
  - **Native SMTP** (`SmtpDriver`) — Pure async Lettre transport with implicit TLS on port 465 and mandatory STARTTLS on every other port.
  - **Memory & MailTrap** (`MemoryDriver`, `MailTrap`) — Zero-I/O in-memory harness with fluent assertions; it is not the hosted Mailtrap service, whose transport v13 removed.
  - **Your own transport** — implement `MailDriver`; see [Writing your own mail transport](../mail-custom-transport.md).
  - **Log** (`LogDriver`) — Metadata-only terminal and file logging (`storage/logs/mail.log`): a timestamp, attachment count and scheduling flag, never recipients, subject or body.
- **🔀 Typed Circuit Breaker & Automatic Failover (`FailoverDriver`):** Fails over only for transport, HTTP 5xx, provider rate-limit, or transient SMTP failures; permanent message/configuration/provider rejection stays on the original error path. `SuppressionUnavailable` and `AttachmentInspectionUnavailable` are `Transient` (retry later) but never failover-eligible. A fallback that returns such an error ends the chain with it; when every driver fails transiently, the result is a `Transient` error, or `RateLimited` with the bounded `Retry-After` when the last driver was rate limited. Every attempt keeps the caller's tenant context or delivery ID, so a wrapped `TenantMailResolver` selects the tenant's driver. Structured tracing exposes bounded decision fields without provider bodies.
- **🏢 Auth-bound Multi-Tenancy Resolver (`TenantMailResolver`):** Select isolated in-process drivers directly from a trusted Core `TenantContext`; registry failures and invalid IDs fail closed.
- **📎 Bounded Attachments & Inline CID Assets:** The shared pre-flight contract caps count and byte size, validates safe basenames/MIME/CID metadata and requires every unique inline CID to be referenced by HTML. Resend, native SES, the SES bearer proxy and SMTP serialize the same owned-byte model, and SendPulse its non-inline attachments; transports copy or Base64-encode as required.
- **🔬 Opt-in Attachment Inspection (`AttachmentInspectionGuard`):** A strict bounded local policy rejects executable magic, spoofed known types, active PDF/SVG, secrets and unsafe text links before transport. Checks follow the case-insensitive declared type, the filename extension and the content signature together, never the declared type alone. A static `AttachmentInspector` adapter boundary supports an independently operated production scanner.
- **🚫 Durable Recipient Suppression (`sqlite`, v13 `postgres`):** `SuppressionGuard` checks manual, hard-bounce and spam-complaint state before transport. The SQLite store binds verified provider/event identities, detects conflicting replay, enforces immutable quotas transactionally and survives restart or multiple local processes; the v13 PostgreSQL store shares that state across hosts.
- **📊 Secret-Minimized Delivery Observability:** `ObservedMailDriver` records only a bounded provider label, terminal outcome, latency, attachment count and scheduling/tenant booleans through a non-failing static observer.
- **⏰ Durable Scheduling (`.send_at()`, `.send_in()`):** SQLite and Redis queues persist schedules for up to 366 days and never claim early; direct Resend delivery uses provider scheduling and rejects a schedule beyond its documented limit (30 days ahead) with `ConfigError` before any request. Real SMTP, SendPulse, Log and SES paths reject future direct delivery and must use a durable queue. The Resend, SendPulse, SES offline fixture and SMTP offline mode apply the same message checks as their live delivery (sender, schedule, body, headers, limits and 7-bit SES addresses).
- **🕵️ Outbound Phishing & Homograph URL Interceptor (`.validate_security()`):** Pre-flight detection of mixed-script Unicode IDN spoofed domains (`pаypal.com` with Cyrillic characters), checked per DNS label of the link host and user-info only, as the text reads and as a browser resolves the link (tabs and newlines removed, `\` read as `/` for HTTP(S), `https:host` and scheme-relative `\\host` forms, percent-encoded and A-label hosts), so single-script IDNs such as `παράδειγμα.gr` or `пример.com` and non-Latin query text are allowed while all-lookalike Cyrillic labels under a non-Cyrillic TLD are rejected, and dangerous URI schemes (`javascript:`, `data:text/html`).
- **↩️ Reply-To (`.reply_to()`):** Replies go to another mailbox than the sender, for example the visitor who filled in a contact form. The pipeline validates it like `from`, and Resend, SendPulse, AWS SES (native and proxy) and SMTP send it (since 13.0.0-alpha.5).
- **📜 RFC 8058 One-Click List-Unsubscribe:** Automatic compliant header injection (`List-Unsubscribe`, plus `List-Unsubscribe-Post: List-Unsubscribe=One-Click` only for an HTTPS unsubscribe URL, as RFC 8058 requires). The unsubscribe email must be one bare address and the URL may not contain whitespace, `<`, `>` or `"`, so neither value can add another header entry.
- **🔤 Automatic Plain-Text Fallback:** Automatic HTML-to-plain-text conversion without manual duplication; an absolute HTTP(S) link keeps its target as `label <URL>` unless the label already is the URL.
- **🔒 Outbound DLP Secret Scanner:** Proactive credential masking (whole-token `AKIA`/`ASIA` AWS access key IDs, passwords, API tokens, bearer tokens and PEM private-key blocks of any `<label>PRIVATE KEY` type, including OpenSSH, EC and encrypted keys) before emails leave your server. The values of `password=`, `secret=`, `api_key=`, `key=` and `token=` are masked when the name starts there (for example `?key=` or `&token=`); a name that only ends in one (`sortkey=`, `client_secret=`) is masked only when its value looks like a token (16 or more base64url/JWT characters that are not a plain word), and after `bearer ` only such a value or an `Authorization:` header value is masked, so `the bearer of this card` stays as written (13.1). In body links, only an opaque `token=` value of an action URL is kept; every other secret-named parameter, `?key=` included, is masked.
- **📦 Async Background Worker Queues:** Native non-blocking dispatch via `rullst-core::queue`.
- **🧪 Explicit offline provider mode:** empty or `mock_*` credentials select `DeliveryMode::OfflineMock`, never perform network I/O, and are inspectable through `OfflineMailMock`.
- **🛠️ Safe CLI Scaffolding:** Generates registered facade-based Welcome, Password Reset, OTP, Invoice, custom, bounded payment-receipt, and explicit D+1/D+3/D+7 dunning mailables, refusing unsafe names/collisions and escaping dynamic HTML.
- **🧾 Payment-Bound PDF Delivery:** The opt-in `capital-invoice` bridge accepts
  only Capital's final evidence-bound `PaidInvoice`, attaches bounded HTML/PDF,
  applies pre-flight and preserves a stable key for the application outbox.

---

## 🚀 Quickstart

### 1. Composing and Sending an Email

```rust,no_run
use rullst_mail::{Mail, Message};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let logo_bytes = b"replace with application-owned PNG bytes";

    let message = Message::new()
        .to("alice@example.com")
        .from("noreply@rullst.dev")
        .reply_to("Support <support@rullst.dev>")
        .subject("Welcome to Rullst!")
        .html(r#"
            <h1>Welcome, Alice!</h1>
            <p>Thanks for joining our platform.</p>
            <img src="cid:app_logo" alt="Logo" />
        "#)
        .attach_cid("app_logo", "logo.png", logo_bytes.to_vec(), "image/png")
        .attach_bytes("welcome_guide.pdf", b"%PDF-1.4...".to_vec(), "application/pdf")
        .send_in(std::time::Duration::from_secs(60)) // Deliver in 1 minute
        .unsubscribe_url("https://rullst.dev/unsub/alice");

    // The mandatory pipeline validates and sanitizes before queueing or delivery.
Mail::send(message).await?;

    Ok(())
}
```

For a schedule that survives process restarts, operate a built-in queue and keep
its worker handle alive:

```rust,no_run
use rullst_core::queue::{Queue, Worker};
use rullst_mail::{register_mail_handler, Mail, Message};

# async fn schedule() -> Result<(), Box<dyn std::error::Error>> {
let queue = Queue::sqlite("sqlite://storage/jobs.db").await?;
let mut worker = Worker::new(&queue).poll_interval(100);
register_mail_handler(&mut worker);
let worker_handle = worker.run()?;

let message = Message::new()
    .to("alice@example.com")
    .subject("Scheduled update")
    .text("Delivered after the durable due time")
    .send_in(std::time::Duration::from_secs(60));
Mail::enqueue(&queue, message).await?;

// Keep `worker_handle` in application state; shut it down during graceful exit.
// `shutdown` also returns the first worker error not yet read with
// `next_error()`, a failed delivery included, so log it rather than fail the
// exit with it.
if let Err(error) = worker_handle.shutdown().await {
    tracing::warn!(%error, "queue worker reported an error before it stopped");
}
# Ok(())
# }
```

Execution begins on the first worker poll after the UTC timestamp and remains
at-least-once. Queue scheduling does not promise exact wall-clock execution,
exactly-once provider delivery, or provider acceptance. Redis promotes
scheduled jobs by its server clock, so the worker accepts a claimed job whose
timestamp is at most 300 seconds ahead of the worker's own clock and fails a
claim that is earlier than that.

The queue has no handler-requested retry: any delivery error, including a
`Transient` or `RateLimited` provider failure and its `Retry-After`, marks the
mail job failed with the error text. Nothing is lost silently, but the job is
sent again only after `Queue::retry_failed_job`. Automate that for transient
failures, or deliver through an outbox with its own retry policy (as account
mail does), when provider blips must be retried without an operator.

Each job carries a random delivery ID from the moment it is enqueued, and every
attempt passes it to the driver (since 13.1). Resend receives it as
`Idempotency-Key` and keeps keys for 24 hours, so within that time a job
repeated after a lost response or a stopped worker does not send a second copy.
While Resend still handles the earlier request, the driver asks again after 1
and 3 seconds and then returns `MailError::DeliveryInProgress`: transient, so
retry it later, but never sent to a failover provider, which could deliver a
second copy.
SMTP, SES and SendPulse have no such key and stay at-least-once. A tenant's job
uses `MailDriver::send_for_tenant_with_delivery_id`; a custom driver that does
not implement it receives `send_for_tenant` as before. Jobs enqueued by 13.0
carry no ID, and 13.0 workers ignore it.

`PaidInvoiceDelivery` also gets a new ID for each `send`. Call
`.deduplicated()` to pass its `delivery_key` instead, so that Resend delivers
that invoice once in 24 hours however often the application sends it. Leave it
out for a "send my receipt again" action, which Resend would then answer with
success without delivering anything.

`Mail::enqueue`, and `Mail::send` after `Mail::init_queue`, run the pre-flight
pipeline and apply the default sender before writing a `rullst_mail_send` job
whose JSON payload is a versioned envelope (schema version 1) holding the
optional tenant ID and the prepared message. Queued jobs store attachment
bytes as one base64 string per attachment. Workers still accept jobs written
with the earlier integer-array encoding, but an older worker cannot read the
base64 form, so upgrade workers before producers during a rolling deployment.

---

### 2. Resilient Multi-Driver Failover (Circuit Breaker)

```rust
use rullst_mail::drivers::{FailoverDriver, ResendDriver, SendPulseDriver};
use std::time::Duration;

# fn build_failover() -> Result<FailoverDriver, rullst_mail::MailError> {
let primary = ResendDriver::try_new("re_...")?;
let fallback_1 = SendPulseDriver::try_new("sendpulse_api_key...")?;

let failover_driver = FailoverDriver::new(primary)
    .with_fallback(fallback_1)
    .with_threshold(3) // Trip circuit after 3 consecutive failures
    .with_cooldown(Duration::from_secs(60)); // Cooldown for 60s
# Ok(failover_driver)
# }
```

---

### 3. Dynamic B2B Multi-Tenancy Routing

```rust,no_run
use rullst_core::security::TenantMembership;
use rullst_mail::{Message, ResendDriver, TenantMailResolver};

async fn send_tenant_message(
    message: &Message,
) -> Result<(), Box<dyn std::error::Error>> {
let resolver = TenantMailResolver::new();
let membership = TenantMembership::try_new(["tenant_globex"])?;
let context = membership.select("tenant_globex")?;

// Register tenant-specific API credentials during application configuration.
resolver.register_for_context(
    &context,
    ResendDriver::try_new("re_globex...")?,
)?;

// The context must be derived from trusted authentication/membership state.
resolver.send_for_context(&context, &message).await?;
Ok(())
}
```

The registry is intentionally process-local. Durable encrypted credential storage,
rotation, and distribution between instances remain application/deployment concerns.

---

### 4. Fast Unit & Integration Testing with `MailTrap`

```rust
use rullst_mail::{Mail, MailTrap, Message};

#[tokio::test]
async fn test_user_registration_email() {
    Mail::set_driver(Box::new(MailTrap::driver()));
    MailTrap::clear();

    let msg = Message::new()
        .to("alice@example.com")
        .subject("Welcome to Rullst!")
        .html("<p>Please verify your email address.</p>")
        .attach_bytes("terms.pdf", b"%PDF...".to_vec(), "application/pdf")
        .unsubscribe_url("https://example.com/unsub/alice");

    Mail::send_now(msg).await.unwrap();

    // Fluent assertions
    MailTrap::assert_sent_to("alice@example.com")
        .with_subject("Welcome to Rullst!")
        .with_body_contains("Please verify your email")
        .with_attachment_count(1)
        .with_attachment_named("terms.pdf")
        .with_unsubscribe_url("https://example.com/unsub/alice");
}
```

---

### 5. Scaffolding Mailables with CLI

```bash
# Generate Welcome & Onboarding email
cargo rullst make:mail WelcomeEmail --welcome

# Generate Time-limited Password Reset email
cargo rullst make:mail PasswordReset --reset

# Generate Two-Factor OTP code email
cargo rullst make:mail OtpVerification --otp

# Generate SaaS Invoice receipt email
cargo rullst make:mail InvoiceReceipt --invoice

# Generate a bounded commercial payment receipt (PaymentReceiptEmail)
cargo rullst make:mail-invoice

# Generate explicit D+1/D+3/D+7 payment-recovery stages
cargo rullst make:mail-dunning
```

The receipt template enables only the `mailer` feature. Its
`international_receipt` constructor records an application-confirmed payment
and states that it is not a tax authorization; it has no NFS-e branch (v13
removed NFS-e from Rullst). The dunning template does not infer due dates,
schedule itself, or mutate access. Both generated `build` paths run the
mandatory mail pre-flight and reject unsafe links; payment evidence, billing
state, scheduling, and policy remain application-owned.

For native payment-bound PDF delivery, enable `rullst-mail/capital-invoice` (or
umbrella `rullst/capital-mail`) and use `PaidInvoiceDelivery::prepare`, then
set the verified sender with `.from(sender)?` (13.0), which re-runs pre-flight.
The subject and PDF name follow the invoice's title label (`Invoice INV-1` and
`invoice-<key>.pdf`, or `Recibo …` and `recibo-<key>.pdf` with
`InvoiceLocale::PtBr`/`Es`); `.subject(...)?` and `.filename(...)?` (a name
ending in `.pdf`) replace them (13.0.0-alpha.5).
It rejects non-final/mock evidence and recipient/amount/currency substitution.
Applications still reconcile webhooks and atomically claim the stable delivery
key; provider acceptance and exactly-once delivery are not promised.

---

### 6. Pre-Flight Deliverability & Disposable Email Filtering

Prevent sender quota waste and fake user signups with built-in deliverability checks and blocked temporary domains:

```rust
use rullst_mail::{is_disposable_email, validate_email_deliverability, Message};

// 1. Direct email address validation
assert!(validate_email_deliverability("user@company.com").is_ok());
assert!(is_disposable_email("spammer@mailinator.com"));

// 2. Pre-flight check before dispatching
let msg = Message::new()
    .to("user@mailinator.com")
    .subject("Welcome!");

if msg.is_disposable() {
    eprintln!("Blocked disposable email address!");
}
```

---

### 7. Composing inspection, suppression, and observability

The wrappers use static dispatch and may be composed around any `MailDriver`.
Enable `rullst-mail/sqlite` (or umbrella `rullst/mail-sqlite`) for the durable
local suppression store:

```rust,no_run
use rullst_mail::{
    AttachmentInspectionGuard, BoundedMailObserver, LocalAttachmentInspector,
    MailDriver, MemoryDriver, Message, MutableSuppressionStore,
    ObservedMailDriver, SqliteSuppressionStore, SuppressionEvent,
    SuppressionGuard, SuppressionReason,
};
use std::time::{SystemTime, UNIX_EPOCH};

# async fn deliver() -> Result<(), Box<dyn std::error::Error>> {
let store = SqliteSuppressionStore::connect(
    "sqlite://storage/mail-suppressions.sqlite",
    100_000,
    500_000,
).await?;

// Only record events after the provider-specific signature was authenticated.
let observed_at = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
store.record(SuppressionEvent::try_new(
    "resend",
    "verified-event-id",
    "blocked@example.com",
    SuppressionReason::HardBounce,
    observed_at,
)?).await?;

let (transport, _) = MemoryDriver::isolated();
let inspected = AttachmentInspectionGuard::new(
    transport,
    LocalAttachmentInspector::strict(),
);
let suppressed = SuppressionGuard::new(inspected, store);
let observer = BoundedMailObserver::new(10_000)?;
let driver = ObservedMailDriver::try_new("memory", suppressed, observer)?;
driver.send(&Message::new()
    .to("recipient@example.com")
    .subject("Bounded delivery")
    .text("Hello"))
    .await?;
# Ok(())
# }
```

`SuppressionEvent` does not verify a webhook signature: a provider-specific
adapter must authenticate the exact event first. SQLite is shared durable local
state, not multi-host replication or encrypted storage. Keep replay IDs at least
as long as every provider's redelivery window. The local attachment inspector is
a bounded heuristic, not antivirus, sandbox execution, recursive archive
inspection or content disarm. The default observer is bounded and process-local;
the host owns any external metrics/tracing sink, retention and alerts.

---

### 8. Authenticated open/click tracking primitives

Generate versioned, purpose-bound HMAC-SHA256 tracking tokens with a mandatory
32-byte secret and bounded validity. HMAC authenticates but does not encrypt:
recipient and target URL remain base64-readable in the current token.
`Message` tracking builders sign the bare address the pipeline delivers to
(`alice@example.com` for `Alice <alice@example.com>`), so set `to` first. The
application owns consent, minimization, retention, redirects and applicable
privacy-law decisions.

```rust
use rullst_mail::{TrackingEngine, TrackingVerifier, PIXEL_1X1_GIF, Message};
use std::time::Duration;

fn tracking_example() -> Result<(), Box<dyn std::error::Error>> {
let secret = b"replace-with-32-or-more-random-key-bytes";
let now_unix_seconds = 1_800_000_000;

// Fluent open & click tracking injection
let tracked_msg = Message::new()
    .to("user@example.com")
    .subject("Monthly Newsletter")
    .html("<p>Check out our <a href=\"https://rullst.dev/pricing\">pricing</a>.</p>")
    .try_with_open_tracking("https://app.com", secret, "campaign_2026")?
    .try_with_click_tracking("https://app.com", secret)?;

let token = TrackingEngine::try_generate_open_token(
    secret,
    "user@example.com",
    "campaign_2026",
    now_unix_seconds,
)?;

// Default verification enforces a 30-day TTL.
let event = TrackingEngine::verify_open_token(secret, &token)?;
println!("Email opened by {} for campaign {}", event.email, event.campaign_id);

// Endpoints needing single-consumption semantics can reject replay explicitly.
let verifier = TrackingVerifier::new(Duration::from_secs(24 * 60 * 60), 100_000)?;
let event = verifier.verify_open_once(secret, &token, now_unix_seconds)?;
let _ = (tracked_msg, event, PIXEL_1X1_GIF);
Ok(())
}
```

`TrackingVerifier` remembers a consumed token until it expires, in the memory
of one process. While `max_entries` live tokens are remembered it refuses a new
one with `TrackingError::ReplayStoreUnavailable`, because forgetting one would
let it count twice. Choose `max_entries` above the opens and clicks you expect
within one TTL. A click endpoint should still redirect the reader on
`ReplayStoreUnavailable` and `ReplayDetected`: take the destination from
`TrackingEngine::verify_click_token_at` and only leave the click uncounted.

---

### 9. Transactional Test Fixtures with `MailFactory`

Quickly generate standard transactional emails for local preview and testing:

```rust
use rullst_mail::MailFactory;

let welcome_msg = MailFactory::fake_welcome("alice@example.com", "Alice", "My SaaS App");
let reset_msg = MailFactory::fake_password_reset("bob@example.com", "https://app.com/reset?token=xyz", 15);
let otp_msg = MailFactory::fake_otp("carol@example.com", "492015", 5);
let invoice_msg = MailFactory::fake_invoice("david@example.com", "INV-2026-001", 9900, "USD");
let alert_msg = MailFactory::fake_security_alert("eve@example.com", "Unrecognized Login", "198.51.100.1", "Chrome / macOS");
```

---

### 10. Native AWS SES v2 with SigV4

Enable the opt-in official SDK transport:

```toml
[dependencies]
rullst-mail = { version = "=13.1.0-rc.2", features = ["aws-ses"] }
aws-config = "1.11"
```

`MAIL_DRIVER=ses` selects native mode when both `AWS_ACCESS_KEY_ID` and
`AWS_SECRET_ACCESS_KEY` exist. `AWS_SESSION_TOKEN` is accepted for temporary
credentials. Without those variables, the existing empty/`mock_*` token rule
selects the offline fixture; a real `AWS_SES_BEARER_TOKEN` is usable only with
an explicit trusted proxy URL. The proxy receives the SES v2 `SendEmail` JSON
shape, including every attachment and inline CID asset as
`Content.Simple.Attachments` (Base64 `RawContent`, `FileName`, `ContentType`,
`ContentDisposition` and `ContentId`). It is checked against the same SES field
limits and 40 MiB encoded estimate as native mode before any request, and
failures return `MailError::ValidationError`. The proxy must forward
attachments or reject the request; Rullst never drops them.

SES does not support SMTPUTF8, so native and proxy requests carry 7-bit ASCII
addresses: an internationalized domain becomes its IDNA A-label
(`maria@bücher.de` is sent as `maria@xn--bcher-kva.de`) and a non-ASCII sender
display name becomes RFC 2047 encoded-words (`=?UTF-8?B?...?=`), while an
all-ASCII sender is sent unchanged. A non-ASCII local part cannot be expressed
and fails before any request with `MailError::ValidationError`. (v13)

Long-running services should inject a refreshing credential provider or a
caller-built SDK config instead of freezing credentials:

This snippet uses the application's direct `aws-config` dependency shown
above, which Rullst does not re-export, so the book doctests do not compile it
(`rust,ignore`):

```rust,ignore
use rullst_mail::{AwsSesDriver, MailDriver, Message, aws_ses_sdk};

# async fn deliver() -> Result<(), Box<dyn std::error::Error>> {
let shared = aws_config::load_defaults(aws_config::BehaviorVersion::latest()).await;
let config = aws_ses_sdk::Config::new(&shared);
let driver = AwsSesDriver::from_native_config(config)?;
driver.send(&Message::new()
    .to("recipient@example.com")
    .from("verified@example.com")
    .subject("Signed by AWS SigV4")
    .text("Hello from Rullst"))
    .await?;
# Ok(())
# }
```

Every native send has a five-second connection deadline and a 30-second
deadline for the whole `SendEmail` operation, the same values as the REST
transports' connection and request deadlines, and is made once: SES may have
accepted a send that timed out, so the SDK never sends it again, even after a
5xx or 429 answer, and the error goes to the caller or the queue's retry. A
config passed to `from_native_config` keeps the timeouts it sets and gets
these for the ones it leaves unset; its retry policy is replaced by a single
attempt, including the standard policy (up to three attempts) that
`aws_config::load_defaults` sets in the example above. (13.1)

The application still owns AWS identity/domain verification, sandbox exit, IAM
least privilege, quotas, reputation, bounce/complaint handling and monitoring.
A successful `MessageId` is provider acceptance, not proof of inbox delivery.
The native adapter rejects SES field limits and an encoded message estimate
over 40 MiB before network I/O; provider 429 responses preserve a bounded
delta-seconds `Retry-After` for failover/retry policy.

---

## ⚙️ Configuration (`Rullst.toml` or Environment Variables)

```toml
[mail]
driver = "resend" # "log" | "memory" | "smtp" | "resend" | "ses" | "sendpulse"
from = "Acme <no-reply@acme.example>" # default sender for messages without `from`
```

The `Mail` facade reads each variable below from the process environment first
and then from the project's `./.env`, which never overrides the environment,
exactly as `Server` reads `DATABASE_URL`; `driver` and `from` in `Rullst.toml`
come last. `LogDriver` reads `MAIL_LOG_PATH` the same way. The staging and
production check uses the `Server` environment precedence (`RULLST_ENV`, then
`APP_ENV`, from the environment and then `.env`, then `[app] env`). A
malformed `.env` fails with `MailError::ConfigError` without echoing its
content.

The settings are read on every facade call, but the driver built from them is
reused while they stay the same, so its HTTP connection pools and native SES
client survive across messages and queue jobs. The SMTP driver keeps no
connection by default: each message opens its own (DNS lookup, TCP, TLS and
`AUTH`) and closes it after sending, so a relay that limits connections or
`AUTH` attempts sees one per message, unless
[connection reuse](#smtp-connection-reuse) is on. A changed setting builds a new driver
for the next message, `Mail::reset_driver()` drops the reused one, and
`MAIL_DRIVER=memory` builds a new `MemoryDriver` per message, which delivers
into the process-wide `MailTrap` store that tests inspect. That store keeps
every message until `MailTrap::clear()`, so a long-running process should not
stay on `memory`. (v13)

Environment variables:
- `MAIL_DRIVER`: Select active driver (`log`, `memory`, `smtp`, `resend`,
  `ses` or its alias `aws_ses`, `sendpulse`). The values of the transports v13
  removed (`sendgrid`, `postmark`, `mailjet`, `mailjet-sandbox`, `mailtrap`,
  `mailtrap-sandbox`, `azure-acs`) fail with `MailError::ConfigError`, which
  names the driver and the migration row, and never fall back to another
  driver. When neither it nor `[mail] driver` is set,
  development and test fall back to `log`, while staging and production
  (`RULLST_ENV`, `APP_ENV` or `[app] env`, as above) return `MailError::ConfigError`
  instead of logging mail that is never delivered. Select `log` explicitly to
  keep metadata-only logging there.
- `MAIL_FROM`: Default sender (v13) for `Mail` facade messages that set no
  `from`, such as generated mailables. It takes precedence over `[mail] from`;
  an explicit `from` on the message always wins. Use one address or
  `Name <address>` that your provider account has verified. An invalid value
  fails every facade send with `MailError::ConfigError`; call
  `Mail::default_sender()` at startup to fail fast. Drivers used directly do
  not read it; the other settings below are read by the facade when it builds
  a driver, and `MAIL_LOG_PATH` by `LogDriver` itself.
- `RESEND_API_KEY`: API key for Resend.
- `SENDPULSE_API_KEY`: Static API key for SendPulse.
- `AWS_REGION`: Region used by native SigV4 signing or SES proxy/mock metadata.
- `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`: Select native SES when the
  `aws-ses` feature is enabled; both must be present.
- `AWS_SESSION_TOKEN`: Optional temporary-credential session token.
- `AWS_SES_BEARER_TOKEN`: Bearer token for an explicit trusted proxy; it is
  never sent to AWS as a substitute for SigV4.
- `AWS_SES_ENDPOINT`: Native SDK base endpoint or complete proxy send URL;
  HTTPS is required except for loopback integration tests.
- `MAIL_HOST`, `MAIL_PORT`, `MAIL_USERNAME`, `MAIL_PASSWORD`: SMTP credentials.
  `MAIL_PORT` defaults to 25 only when unset or empty; any other value must be
  an integer from 1 to 65535, or the facade returns `MailError::ConfigError`.
- `MAIL_SMTP_REUSE_CONNECTIONS`: `true` keeps SMTP connections open between
  messages; `false` or unset does not (13.1.0). See
  [connection reuse](#smtp-connection-reuse) for its three limits.
- `MAIL_LOG_PATH`: Path for log file (default: `storage/logs/mail.log`).

For Resend, SendPulse and the SES fixture/proxy,
an empty credential or one beginning with `mock_` selects the deterministic
offline fallback. Use `driver.delivery_mode()` and
`OfflineMailMock::deliveries()` to assert this explicitly in tests. The
process-wide capture keeps only the newest 1,000 deliveries and at most 64 MiB
of their subject, body and attachment bytes, and the first capture in a process
logs a `mail.offline_mock.active` warning. All four built-in offline modes
(Resend, SendPulse, the SES offline fixture and SMTP) run the same message checks
as their live delivery (sender, schedule, body, attachment MIME/limits, headers
and 7-bit SES addresses) before capturing, so a test with `mock_*` credentials
refuses what the provider path refuses.

In staging and production, the `Mail` facade refuses an empty or unset
`RESEND_API_KEY`, `SENDPULSE_API_KEY` or SES proxy token
(`AWS_SES_TOKEN`/`AWS_SES_BEARER_TOKEN`, when no AWS keys select native SES),
and an empty `MAIL_HOST` (an unset one means `127.0.0.1`, see below), with
`MailError::ConfigError`, instead of capturing every message
in the offline mock and reporting success. An explicit `mock_*` value stays
allowed there, and development and test keep the empty-credential fallback.
Drivers built directly with `try_new` do not read the environment and keep
the empty-credential rule above (since 13.0.0-rc.1).

Every real transport needs a sender that the provider account has verified:
the message's `from`, or, for `Mail` facade sends, the `MAIL_FROM` /
`[mail] from` default. Without either, delivery fails with
`MailError::ConfigError` before any request, and the error names both
settings. Transports never invent a sender.

SMTP selects the offline fallback only explicitly: an empty or `mock_*`
`MAIL_HOST`, or a `mock_*` username or password. A real host without
credentials is an unauthenticated relay and receives real delivery, so
`MAIL_DRIVER=smtp` without `MAIL_HOST` sends to `127.0.0.1:25`; since
13.1.0-rc.2 the `Mail` facade logs a warning when it builds that driver in
staging or production. A username
without a password, or the reverse (blank values count as missing), returns
`MailError::ConfigError` instead of falling back to the mock.

Port 465 uses implicit TLS (SMTPS); every other port, including the facade's
default 25 and the usual submission port 587, requires STARTTLS. Plaintext is
never used: a server that does not offer STARTTLS, or presents a certificate
that is not valid for `MAIL_HOST`, fails with a typed transport error, so a
local relay needs a certificate valid for the configured host name.

### SMTP connection reuse

Opt-in since 13.1.0. A connection that delivered a message stays open and
carries the next one, which saves the DNS lookup, the TCP and TLS handshakes
and `AUTH`. Set `MAIL_SMTP_REUSE_CONNECTIONS=true` for the `Mail` facade, or
build and keep a driver:

```rust,no_run
# fn build() -> Result<(), rullst_mail::MailError> {
use rullst_mail::{SmtpDriver, SmtpReuse};
use std::time::Duration;

let limits = SmtpReuse::new()
    .max_connections(5)?
    .idle_timeout(Duration::from_secs(20))?;
let driver = SmtpDriver::try_new(
    "smtp.example.com",
    587,
    Some("user".to_string()),
    Some("password".to_string()),
)?
.with_connection_reuse(limits);
# let _ = driver;
# Ok(())
# }
```

| Setting | `SmtpReuse` method | Default | Range |
| :--- | :--- | ---: | :--- |
| `MAIL_SMTP_MAX_CONNECTIONS` | `max_connections` | 3 | 1 to 100 |
| `MAIL_SMTP_IDLE_SECONDS` | `idle_timeout` | 30 | 1 to 600 |
| `MAIL_SMTP_MESSAGES_PER_CONNECTION` | `messages_per_connection` | 100 | 1 to 10,000 |

A value outside its range is `MailError::ConfigError` naming the setting. Keep
the idle time below the relay's own.

- **Maximum.** It counts busy and idle connections of one driver, so of one
  process with the facade. When all are busy, `send` waits for one without a
  time limit of its own; wrap it in `tokio::time::timeout` to bound it.
- **Lost before the content.** An idle connection is checked with `NOOP`
  first. If the relay closed it, or ends the session (a dropped connection,
  `421`, or a `4xx` reply to `MAIL`) before any message content was sent, the
  message goes once over a new connection. A refused recipient is not retried.
- **Lost with the content.** Once content was being sent, a lost connection is
  a `MailError::TransportError` and the driver does not send the message
  again, because the relay may have accepted it. A caller that retries that
  error, such as a queue job or `FailoverDriver`, can deliver a second copy,
  as it can without reuse.
- **Replies.** Only a `2xx` reply to the content is a delivery. Another reply
  that is not a refusal is an error, and that connection is closed.
- **Failures.** A failed connection, TLS handshake or `AUTH`, a refused
  message and a cancelled `send` never leave a connection in use.
- **Settings.** A changed host, port, user name or password never uses an
  earlier connection.
- **Runtimes.** A connection is reused only on the Tokio runtime that opened
  it. A send from another runtime opens its own.
- **Shutdown.** A connection says `QUIT` when its idle time or message count
  is reached, or after a refused message, and closes without waiting for the
  reply. When the driver is dropped or the process ends, the idle
  sockets are closed without `QUIT`; they carry no message.

`SmtpDriver::connections_opened()` counts the connections a driver started to
open. To compare both modes against your own server, set `SMTP_CHECK_HOST`,
`SMTP_CHECK_USERNAME`, `SMTP_CHECK_PASSWORD` and `SMTP_CHECK_TO` (your own
address) and run this in a checkout of the repository:

```bash
cargo run -p rullst-mail --release --features mail-smtp --example smtp_reuse_check
```

---

## Scope and product boundaries

`rullst-mail` is a transactional-delivery library, not a marketing CRM or a
claim that third-party delivery infrastructure is unnecessary.

Implemented building blocks include:

- typed message construction and escaped generated templates;
- explicit SMTP, Resend, SendPulse, log and memory drivers, plus the
  opt-in official-SDK SES v2 transport and bounded SES proxy/mock adapter;
- deterministic offline mode for empty or `mock_*` provider credentials;
- an in-memory `MailTrap` and `MailFactory` fixtures;
- bounded retry/failover helpers, tenant-driver resolution, attachments,
  provider-specific scheduling fields, and durable SQLite/Redis due times;
- opt-in attachment inspection, process-local, shared-local SQLite or (v13)
  shared PostgreSQL suppression, and
  content-minimized local delivery observations;
- HMAC-authenticated (not encrypted) tracking tokens with expiry/replay helpers,
  URL checks, and bounded secret-redaction heuristics.

These components do not provide deliverability, sender-domain reputation,
legal consent, unsubscribe policy, durable campaign orchestration, a visual
marketing editor, or a production inbox. Provider acceptance is not proof of
delivery. Tracking pixels/links have privacy and consent implications that the
application must evaluate for each jurisdiction and use case.

Choose a delivery provider and operational policy based on measured volume,
region, data processing terms, bounce/complaint handling, retention, cost, and
failover tests. Rullst publishes no universal latency, price, or feature
comparison against commercial platforms.

Recipients are parsed once by the pre-flight pipeline. It accepts one bare
address, `<address>` or `Name <address>` (the name may be quoted), and hands the
bare address to suppression, the disposable-domain check and every transport,
so a display name is not delivered. Lists, groups, comments, quoted local parts,
domain literals and malformed brackets are rejected with
`MailError::ValidationError`. Suppression events and lookups use the same
parser; anything it rejects fails closed. Suppression keys compare the domain
case-insensitively and key an internationalized domain by its IDNA A-label
(`bücher.de` and `xn--bcher-kva.de` share one entry); a non-ASCII local part
cannot be keyed, so `SuppressionGuard` rejects it with `ValidationError` rather
than reporting `SuppressionUnavailable`.

The local part is compared exactly, as in 13.0, so a bounce recorded for
`alice@example.com` does not block `Alice@example.com`. To ignore its case, wrap
the store in `CaseInsensitiveSuppressionStore::new(store)` (since 13.1) both
where events are recorded and in the guard. It works with every store and
leaves stored keys as they are: an event for `Alice@example.com` is recorded
under that spelling and under `alice@example.com`, which counts twice toward
the store's limits, and a lookup checks both. An entry recorded without the
wrapper for a spelling with uppercase letters blocks only that spelling until
an event for the address is recorded again through the wrapper.

The pre-flight pipeline rejects a subject over 2 KiB, or an HTML or plain-text
body over 2 MiB each, with `MailError::ValidationError` before any content scan.
Oversized content is rejected, never truncated. The link, homograph and
secret-redaction scans are single forward passes, so their cost grows linearly
with the bounded body. They still run on the calling task; bound user-supplied
text at the request edge as well.

The local inspector chooses its checks from the declared MIME type (compared
case-insensitively), the filename extension and the content signature
together. Both policies reject executable magic, executable or script-host
extensions (`.exe`, `.bat`, `.cmd`, `.ps1`, `.vbs`, `.js`, `.hta`, `.lnk` and
similar), SVG by type, extension or content, active PDF content wherever a
`%PDF-` header appears in the first KiB, and a declared type that disagrees
with a known extension or signature. `strict()` also rejects HTML extensions,
HTML/script markup or `javascript:`/`vbscript:` URIs, unknown extensions, any
declared type it does not inspect other than `application/octet-stream` (so a
`text/html` attachment named `invoice.txt` is rejected), and opaque formats;
`allowing_opaque()` still accepts HTML and other opaque content. PDF names written with `#xx` escapes or inside compressed streams are
not decoded.

Markup is classified the way a browser parses it, not by its first bytes: a
document opening with `<` is SVG or active (X)HTML by its root element after
any XML declaration, processing instruction, comment or DOCTYPE, matched after
an optional `prefix:` (`<s:svg>`, `<h:html>`), and by the SVG or XHTML
namespace URI anywhere in it, also when written with character references.
Markup that declares DTD entities, which can assemble a namespace URI from
pieces, is treated as SVG unless its root is `html`, and a UTF-16 document is
read by its byte-order mark. (v13)

`LocalAttachmentInspector` copies an attachment of 64 KiB or more and scans it
on a thread of its own, at most one per CPU at a time, so a large message
does not hold a runtime worker (since 13.1). Smaller attachments, and calls
outside a Tokio runtime, are scanned on the calling task.

Attachment limits are 32 items, 20 MiB per item and 25 MiB of raw bytes in
aggregate before transport encoding. Provider/account limits can be lower. The
base pipeline validates metadata but treats bytes as opaque. The opt-in local
inspector recognizes only its documented bounded formats and heuristics; use a
production scanner adapter when malware, archive, sandbox or CDR policy is
required.
