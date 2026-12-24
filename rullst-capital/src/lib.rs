//! Provider-neutral billing for Rullst: checkout, subscriptions, signed
//! webhooks, quotas and entitlements.
//!
//! [`BillingProvider`] and [`MeteredBillingProvider`] are the provider
//! contracts. [`StripeProvider`] and [`InfinitePayProvider`] are the supported
//! adapters. Built with [`InfinitePayProvider::checkout`], InfinitePay creates
//! payment links on InfinitePay's public Checkout API and confirms each
//! unsigned notification with `payment_check` against the server-side amount;
//! it has no subscriptions or portal. [`OneOffCheckoutRequest`] is the
//! provider-neutral one-off checkout, and
//! [`WebhookVerificationMode::ConfirmedAtSource`] marks unsigned notifications
//! that only [`BillingProvider::confirm_one_off_payment`] can turn into a
//! payment. Other gateways implement the traits in application code, with
//! [`providers::ProviderRequest`] for Capital's HTTP rules. Empty or `mock_*`
//! credentials select deterministic offline fixtures.
//!
//! The crate also provides webhook signature, freshness and replay verification
//! (the default `axum` feature adds the `verify_webhook` middleware), the
//! [`Billable`] facade, shared quotas ([`QuotaGate`]), plan
//! [`entitlements`], immediate charges, coupons and trials, metered usage and
//! payment-bound invoices in integer minor units with localized labels
//! ([`Invoice`], [`InvoiceLocale`], [`PaidInvoice`]).
//!
//! **Maturity: Extension**
//! ([tiers](https://rullst.github.io/Rullst/book/maturity.html)). Cargo
//! features: `axum` (default),
//! `actix`, `invoice-pdf`, `quota-sql`, `webhook-sql` and `conformance` (the
//! `conformance` module, a kit that checks an application-owned [`BillingProvider`]).
//! v13 removed the other payment providers, payouts and NFS-e.
//!
//! See the [book page](https://rullst.github.io/Rullst/book/crates/capital.html)
//! and the [README](https://github.com/Rullst/Rullst/blob/main/rullst-capital/README.md).
//!
//! # Reporting problems
//!
//! If this crate does not behave as documented, open an issue at
//! <https://github.com/Rullst/Rullst/issues/new/choose> with the Rullst version,
//! enabled features, platform and a minimal reproduction, without secrets or
//! private data. Report security vulnerabilities privately as described in
//! [`SECURITY.md`](https://github.com/Rullst/Rullst/blob/main/SECURITY.md),
//! never in a public issue.
#![cfg_attr(docsrs, feature(doc_cfg))]

pub mod billable;
pub mod capital;
pub mod charge;
pub mod checkout;
#[cfg(feature = "conformance")]
pub mod conformance;
mod currency;
pub mod customer;
pub mod dashboard;
pub mod entitlements;
pub mod error;
pub mod invoice;
pub mod one_off;
pub use one_off::*;
pub mod one_time_checkout;
pub mod providers;
pub mod quota;
pub mod stripe_checkout_event;
pub use one_time_checkout::*;
pub mod one_time_event;
pub use one_time_event::*;
pub mod stripe_event;
pub mod stripe_snapshot;
pub mod subscription;
pub mod usage;

#[cfg(any(feature = "quota-sql", feature = "webhook-sql"))]
mod sql_conflict;
#[cfg(any(feature = "quota-sql", feature = "webhook-sql"))]
mod sql_pool;
#[cfg(any(feature = "axum", feature = "actix", feature = "webhook-sql"))]
pub mod webhook;

pub use billable::*;
pub use capital::*;
pub use charge::*;
pub use checkout::*;
pub use customer::*;
pub use dashboard::*;
pub use error::*;
pub use invoice::*;
pub use quota::*;
pub use stripe_checkout_event::*;
pub use stripe_event::*;
pub use stripe_snapshot::*;
pub use subscription::*;
pub use usage::*;

#[cfg(any(feature = "axum", feature = "actix", feature = "webhook-sql"))]
pub use webhook::*;
