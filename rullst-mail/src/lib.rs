//! # `rullst-mail` — Transactional Email & Mailables Engine
//!
//! Provides typed, bounded primitives for transactional emails with built-in:
//! - **RFC 8058 One-Click List-Unsubscribe** headers
//! - **Automatic Plain-Text Fallback** derivation
//! - **In-Memory MailTrap & Fluent Assertions** (a local test harness, not the
//!   hosted Mailtrap service)
//! - **Outbound DLP Secret Scanner** (AWS keys, passwords, bearer tokens)
//! - Delivery drivers for **Resend**, **AWS SES**, **SendPulse** and **SMTP**, plus
//!   **Log**, **Memory** and **Failover**; other providers implement [`MailDriver`]
//! - **Dynamic Multi-Tenancy Resolver** (`TenantMailResolver`)
//! - **Resilient Circuit Breaker & Automatic Failover** (`FailoverDriver`)
//! - Opt-in attachment inspection, recipient suppression, and minimized observations
//!
//! **Maturity: Extension**
//! ([tiers](https://rullst.github.io/Rullst/book/maturity.html)): optional, and
//! supported for its documented scope. The default build covers the `Mail`
//! facade, Resend, SendPulse, Log, Memory and the SES offline fixture and
//! bearer proxy. Opt-in Cargo features: `mail-smtp` (`SmtpDriver`), `aws-ses`
//! (native SES v2 through the official SDK), `sqlite` and `postgres` (durable
//! suppression stores), `capital-invoice` (payment-bound invoice delivery) and
//! `conformance` (a kit that checks an application-owned [`MailDriver`]).
//! v13 removed the SendGrid, Postmark, Mailjet, Mailtrap and Azure
//! Communication Services transports.
//!
//! See the [book page](https://rullst.github.io/Rullst/book/crates/mail.html) and the
//! [README](https://github.com/Rullst/Rullst/blob/main/rullst-mail/README.md).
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
// `println!` and `eprintln!` panic when the stream fails, as when the program
// that read it has exited.
#![cfg_attr(not(test), deny(clippy::print_stdout, clippy::print_stderr))]

pub mod account;
pub mod action;
pub mod attachment;
#[cfg(feature = "conformance")]
pub mod conformance;
pub mod drivers;
mod entities;
pub mod error;
pub mod facade;
pub mod factory;
pub mod feedback;
pub mod inspection;
pub mod message;
// The file stays beside the transports that use it; the module is only
// reachable here, at `rullst_mail::mock`.
#[path = "drivers/mock.rs"]
pub mod mock;
pub mod observability;
#[cfg(feature = "capital-invoice")]
pub mod paid_invoice;
pub mod pipeline;
pub mod resolver;
pub mod security;
pub mod suppression;
pub mod tracking;
pub mod validator;
pub mod worker;

/// Official AWS SES v2 SDK re-export used by native driver configuration.
#[cfg(feature = "aws-ses")]
pub use aws_sdk_sesv2 as aws_ses_sdk;

pub use account::{AccountEvent, AccountMail, MailLocale, MailPurpose};
pub use action::ActionLink;
pub use attachment::*;
pub use drivers::*;
pub use error::*;
pub use facade::*;
pub use factory::*;
pub use feedback::{
    MailFeedbackError, MailFeedbackKind, ResendFeedbackVerifier, VerifiedMailFeedback,
};
pub use inspection::*;
pub use message::*;
pub use observability::*;
#[cfg(feature = "capital-invoice")]
pub use paid_invoice::*;
pub use pipeline::*;
pub use resolver::*;
pub use security::*;
pub use suppression::*;
pub use tracking::*;
pub use validator::*;
pub use worker::*;

#[cfg(test)]
#[path = "lib_tests.rs"]
mod tests;

#[cfg(test)]
mod test_support;

#[cfg(kani)]
#[cfg_attr(mutants, mutants::skip)]
mod kani_proofs {
    use super::*;

    #[kani::proof]
    fn proof_message_builder_recipient() {
        let msg = Message::new().to("user@rullst.dev").subject("Hello");
        assert!(!msg.to.is_empty());
        assert!(!msg.subject.is_empty());
    }
}
