# Rullst Capital: billing boundaries

> **Vision preserved:** capabilities removed from the usable-today contract are
> still evaluated item by item in the [capability ledger](capability-ledger.md#capital-and-billing-vision),
> including whether each one is worth implementing and why.

`rullst-capital` provides provider-neutral billing abstractions, revenue
metrics, verified webhook plumbing and two payment-provider adapters: Stripe
(supported) and InfinitePay (supported since 13.0.0-alpha.5: one-off payment links on its public
Checkout API, each unsigned notification confirmed with `payment_check`; see
[gateways with unsigned webhooks](capital-custom-provider.md#gateways-with-unsigned-webhooks)).
Provider capabilities are not uniform: consult the adapter API and its tests
before depending on a particular checkout, refund or webhook operation.
Other gateways are integrated in application code by implementing the provider
traits; see [Writing your own payment provider](capital-custom-provider.md).

v13 removed the Paddle, Lemon Squeezy, Polar, Razorpay, Mercado Pago, Alipay,
Coinbase Commerce, PicPay and Wise (payout) adapters and the NFS-e fiscal
preparation module. NFS-e was never validated with a real municipality and may
return as a separate product outside Rullst. See the
[v13 migration guide](migration-v13.md) row "Capital providers and NFS-e
removed".

`RevenueDashboardManager` is a bounded process-local presentation source.
Applications call `update_metrics` with values reconciled from their durable
billing database and call `record_event` after a verified webhook path. Recording
an event deliberately does not invent a plan price, fee, currency or subscriber
count from its event name.

## Payment providers

Initialize only the provider required by the application and treat credentials
as deployment secrets. An empty or `mock_*` API credential selects the
adapter's deterministic offline behavior instead of a live request where that
adapter documents support for it, so verify that production credentials are
present. An empty webhook secret is a configuration error; a
`mock_*` webhook secret selects mock verification, which the production webhook
middleware rejects.

Every reviewed live method uses the same pooled outbound client with a
five-second connect timeout, twenty-second whole-request timeout, disabled
redirects and ambient proxy discovery, and one-MiB JSON limit. Returned
checkout locations must be bounded absolute HTTPS URLs without credentials or
fragments. `CapitalError::Provider` exposes redacted static provider/operation
labels, failure kind, optional HTTP status and bounded numeric `Retry-After`.
Its permanent/transient/rate-limited class is evidence for application policy,
not permission to repeat a mutation. Only retry after proving that the exact
operation forwards a persisted idempotency key and retaining reconciliation.

### Immediate charges without raw payment data

`Billable::charge_with` accepts only a provider-tokenized customer and payment
method. Amounts are integer minor units and every attempt needs an
application-owned idempotency key. The reviewed live adapter is Stripe Payment
Intents; other billing adapters fail with `UnsupportedOperation` instead of
pretending to charge.

```rust,no_run
use rullst_capital::{Billable as _, CapitalError, StripeProvider};

async fn collect_order<Account>(
    account: &Account,
    stripe: &StripeProvider,
) -> Result<(), CapitalError>
where
    Account: rullst_capital::Billable + Sync,
{
    let receipt = account
        .charge_with(
            stripe,
            4_990, // BRL 49.90 in cents
            "BRL",
            "cus_provider_owned",
            "pm_provider_tokenized",
            "order_42-attempt_1",
        )
        .await?;
    if receipt.is_succeeded() {
        // Reconcile durable order state; do not grant access from this alone.
    }
    Ok(())
}
```

The application must establish the customer's authority over both provider
IDs, retain the key with its order, reconcile signed webhooks and handle
mandate/SCA rules. Empty/`mock_*` credentials produce a deterministic receipt
with the distinct non-success `ChargeStatus::Mock`; it must never grant access
or be booked as revenue. This API has no raw-card field and never guesses
currency.

### One-time Stripe checkout

For a single purchase, `StripeProvider::create_one_time_checkout` takes a
`StripePaymentCheckoutRequest` built from an existing customer and a
`StripeOneTimePrice` from a server-owned allowlist. It re-reads the active
Stripe price and requires the amount and currency shown to the buyer before
creating a `mode=payment` session with one card-funded item. The
[crate README](https://github.com/Rullst/Rullst/blob/main/rullst-capital/README.md#one-time-stripe-checkout)
has an example. Three points are easy to miss:

- `success_url` and `cancel_url` must be HTTPS, except `http://localhost`,
  `127.0.0.1` or `[::1]`, which a `mock_` key accepts for local development
  (since 13.0.0-alpha.5); a live key refuses them with `ConfigurationError`
  before any request.
- The production CSRF baseline answers Stripe's webhook `POST` with 403 until
  the route's exact path is listed in `[security] csrf_signed_webhook_paths` of
  `Rullst.toml`. List only a path whose handler verifies the signature. List
  it in `[security] waf_body_exempt_paths` as well: the WAF otherwise refuses
  an event whose payer-typed text matches a body signature
  ([webhook bodies](security-layers.md#webhook-bodies)).
- Grant access only after `verify_one_time_event` and a fresh
  `read_one_time_receipt`, never from the return URL or a mock receipt.

## Provider-specific metered usage

Use the static-dispatch `MeteredBillingProvider` boundary for new code.
`StripeMeterEvent` requires the authoritative `cus_*` customer, configured
meter event name, positive quantity, timestamp and a unique visible identifier;
the adapter sends the default `stripe_customer_id`/`value` payload and binds all
of those fields in the accepted response.

The response is capped at one MiB and offline credentials return a
deterministic `UsageStatus::Mock`. Stripe provides only rolling identifier
deduplication. A custom adapter whose provider has no event-key field reports
`UsageDeduplication::ApplicationOutboxRequired`; the application must then
atomically claim `event_key()` in a durable outbox before sending. It must also
reconcile invoices and derive quotas/entitlements from authoritative state. The
old uniform `BillingProvider::report_usage` remains source-compatible for mocks
but fails closed in live Stripe configurations instead of guessing required
fields.

## Coupons and relative trial extensions

`CouponCode` validates/redacts the provider coupon identifier, while a
statically dispatched `SubscriptionHandle` applies it. Stripe uses the current
expanded `discounts[0][coupon]` update and binds the response to the requested
subscription/coupon. Adapters without reviewed subscription-discount contracts,
and InfinitePay, which has no subscriptions, return `UnsupportedOperation`
instead of silently succeeding.

`handle.extend_trial(15)` resolves a bounded 15-day expiration from the current
UTC clock. Retryable workers should persist the command creation time and call
`extend_trial_days_at(15, command_created_at)`; this emits the same absolute
expiration on every attempt. `set_trial_end` is available for explicit
reconciliation. Stripe has bounded protocol/response-binding tests for trial
updates. Authorization, command serialization, billing-cycle
policy, webhook reconciliation and live account acceptance remain host/release
responsibilities. See the [billing tutorial](tutorials/19-saas-billing-capital.md#7-use-a-bounded-subscription-handle-and-grace-period).

## Shared subscriptions and strict resource quotas

One Team/Workspace model can own `Billable` and its tier policy while every
authorized member uses the same bounded `BillingSubject`. Derive that subject
from trusted `TenantContext`, never from a client-selected owner ID.
`Billable::quota_request` derives the limit from `tier_limit`; `QuotaGate`
reserves before invoking a create operation, suppresses an exact retry and
compensates an ordinary callback error.

`InMemoryQuotaStore` provides deterministic process-local behavior. Enable
`quota-sql` directly or `capital-quota-sql` on the umbrella crate for a durable
unique-claim and conditional-counter implementation on SQLite, PostgreSQL,
MySQL and MariaDB. Whenever quota and creation must commit atomically, open a
transaction with `SqlQuotaStore::begin` (since 13.1.0), call
`reserve_with_transaction` and perform the domain insert in that same
transaction. Prefer `begin` to `pool().begin()`: on MySQL and MariaDB, a request
dropped while `pool().begin()` waits for the server returns its connection to
the pool inside a transaction.
The [complete tutorial](tutorials/19-saas-billing-capital.md#8-enforce-one-shared-workspace-quota-before-creation)
shows this path and its replay semantics.

The application still owns membership, authoritative tier/webhook state,
migrations, reconciliation of abandoned standalone reservations and adapters
for Turso or non-relational stores. Rullst does not intercept writes performed
outside the explicit quota boundary.

## Payment-bound invoice PDF and delivery

Enable the umbrella `capital-mail` feature (or Capital's `invoice-pdf` and
Mail's `capital-invoice` features separately). `Invoice::bind_succeeded_charge`
rejects non-final/mock receipts and any recipient, minor-unit total or currency
mismatch. Amounts are integers in the currency's smallest unit
(`Invoice::new(id, email, date, "BRL").with_item("Plan", 4_990)`), and the
labels are English unless the invoice uses `with_locale(InvoiceLocale::PtBr)`,
`InvoiceLocale::Es` (both say "Recibo", since Capital issues no tax invoice) or
edited `InvoiceLabels`. `PaidInvoiceDelivery::prepare` then creates escaped HTML,
a bounded native PDF attachment and a message that has already passed Mail
pre-flight, with the title label as subject and file name (`subject(...)` and
`filename(...)` replace them).
It can use the configured facade, a tenant route or an explicit static driver.

The returned stable `delivery_key` is for a unique durable outbox record owned
by the application. Rullst does not infer a webhook, claim that key atomically,
guarantee attachment support at every provider or promise exactly-once
delivery. See the [SaaS billing tutorial](tutorials/19-saas-billing-capital.md#4-render-and-deliver-the-invoice-only-after-final-success).

Webhook endpoints must use the Capital verification middleware. Its Axum and
opt-in Actix adapters call the same canonical verifier. For supported protocols
it performs cryptographic verification, timestamp freshness checks where the
protocol signs a timestamp (Stripe), a two-megabyte body
limit, and bounded replay protection before the application receives a
normalized event. A webhook route may receive a narrowly scoped CSRF exemption
only when this verifier remains mandatory on that exact route. See the
[payment guide](payment-gateways-guide.md#actix-web-adapter) for Actix setup.

The default store is process-local. The opt-in `webhook-sql` feature
(`capital-webhook-sql` on the umbrella crate) persists
bounded provider-scoped payload digests or stable event IDs across SQLite,
PostgreSQL, MySQL, and MariaDB processes. SQL-backed middleware is a replay
firewall that claims before dispatch, not exactly-once delivery. For an atomic
relational business transition, open the domain transaction with
`SqlWebhookReplayStore::begin`, use the verified provider event ID with
`check_and_record_event_key_with_transaction` in it and do
not pre-claim it through SQL middleware. Cross-system effects still require an
outbox, idempotent consumers, and reconciliation.

```rust,no_run
use rullst::web::axum::{routing::post, Router};
use rullst_capital::verify_webhook;

async fn billing_webhook() {
    // Read the verified event inserted by the middleware in real handlers.
}

let router: Router = Router::new()
    .route("/webhooks/billing", post(billing_webhook))
    .layer(rullst::middleware::from_fn(verify_webhook));
```

## Operational checklist

- Derive tenant identity from an authenticated context, not an arbitrary client
  header.
- Keep webhook secrets non-empty, rotate them, and retain replay state according
  to the provider contract.
- Reconcile provider events idempotently in the application database.
- Treat Studio revenue panels as observability views, not an accounting ledger.
- Verify every adapter capability in a sandbox before enabling live traffic.
