// src/drivers/smtp.rs — Native async SMTP driver with RFC 8058 support.

use super::traits::MailDriver;
#[cfg(feature = "mail-smtp")]
use super::{DeliveryMode, credential_mode};
use crate::error::MailError;
use crate::message::Message;
#[cfg(feature = "mail-smtp")]
use crate::mock::{record_offline_delivery, validate_credential};
#[cfg(feature = "mail-smtp")]
use crate::pipeline::DeliveryPipeline;
use async_trait::async_trait;
#[cfg(feature = "mail-smtp")]
use std::sync::atomic::{AtomicU64, Ordering};

#[cfg(feature = "mail-smtp")]
#[path = "smtp/connection.rs"]
mod connection;
#[cfg(feature = "mail-smtp")]
#[path = "smtp/pool.rs"]
mod pool;
#[cfg(feature = "mail-smtp")]
#[path = "smtp/reuse.rs"]
mod reuse;
#[cfg(feature = "mail-smtp")]
pub use reuse::SmtpReuse;

/// An SMTP mail driver.
///
/// It opens and closes one connection per message unless
/// [`Self::with_connection_reuse`] turns reuse on.
#[cfg(feature = "mail-smtp")]
#[non_exhaustive]
pub struct SmtpDriver {
    /// SMTP server hostname or IP.
    pub host: String,
    /// SMTP port. Port 465 uses implicit TLS (SMTPS); every other port, such
    /// as 587 or 25, uses mandatory STARTTLS.
    pub port: u16,
    /// Optional username for authentication.
    pub username: Option<String>,
    /// Optional password for authentication.
    pub password: Option<String>,
    /// The connections kept open between messages, when reuse is on.
    pool: Option<pool::SmtpPool>,
    opened: AtomicU64,
    /// Only the tests, whose relay has a certificate and a port of its own,
    /// set it.
    fixture: Option<Fixture>,
}

/// What a loopback test relay needs a driver to know.
#[cfg(feature = "mail-smtp")]
#[derive(Clone)]
struct Fixture {
    /// Trusted besides the public certificate authorities.
    root: lettre::transport::smtp::client::Certificate,
    /// Replaces what the port says.
    tls: SmtpTls,
}

#[cfg(feature = "mail-smtp")]
impl SmtpDriver {
    /// Creates an SMTP driver after validating its configuration.
    pub fn try_new(
        host: impl Into<String>,
        port: u16,
        username: Option<String>,
        password: Option<String>,
    ) -> Result<Self, MailError> {
        let driver = Self {
            host: host.into(),
            port,
            username,
            password,
            pool: None,
            opened: AtomicU64::new(0),
            fixture: None,
        };
        driver.validate_config()?;
        Ok(driver)
    }

    /// Keeps connections open between messages, within `limits` (13.1.0).
    ///
    /// Keep the driver: its connections close when it is dropped. The
    /// connections belong to this driver and to its host, port and
    /// credentials; changing one of those fields closes the idle ones.
    ///
    /// - A send that finds [`SmtpReuse::max_connections`] busy waits.
    /// - An idle connection is checked with `NOOP` before it carries a
    ///   message. If the relay closed it, or ends the session before any
    ///   message content was sent, the message goes over a new connection.
    /// - Once content was being sent, a lost connection is an error and the
    ///   driver never sends that message again: the relay may have accepted
    ///   it. A caller that retries the error may deliver it twice, as without
    ///   reuse.
    /// - A failed or cancelled send closes its connection.
    /// - A connection is reused only on the Tokio runtime that opened it.
    pub fn with_connection_reuse(mut self, limits: SmtpReuse) -> Self {
        self.pool = Some(pool::SmtpPool::new(limits));
        self
    }

    /// How many SMTP connections this driver has started to open, including
    /// failed attempts (13.1.0). Without reuse it is one per message sent.
    pub fn connections_opened(&self) -> u64 {
        self.opened.load(Ordering::Relaxed)
    }

    fn tls_parameters(&self) -> Result<lettre::transport::smtp::client::TlsParameters, MailError> {
        let builder = lettre::transport::smtp::client::TlsParameters::builder(self.host.clone());
        let builder = match &self.fixture {
            Some(fixture) => builder.add_root_certificate(fixture.root.clone()),
            None => builder,
        };
        builder.build().map_err(|_| invalid_relay())
    }

    fn tls(&self) -> SmtpTls {
        self.fixture
            .as_ref()
            .map_or_else(|| smtp_tls_for_port(self.port), |fixture| fixture.tls)
    }

    /// Returns whether SMTP or the deterministic offline fallback will be used.
    ///
    /// The offline fallback is selected only explicitly: by an empty or
    /// `mock_*` host, or a `mock_*` username or password. A real host without
    /// credentials is an unauthenticated relay and receives real delivery.
    pub fn delivery_mode(&self) -> DeliveryMode {
        if self.host.trim().is_empty() || credential_mode(&self.host) == DeliveryMode::OfflineMock {
            return DeliveryMode::OfflineMock;
        }
        let explicit_mock = [self.username.as_deref(), self.password.as_deref()]
            .into_iter()
            .flatten()
            .any(|value| value.trim().to_ascii_lowercase().starts_with("mock_"));
        if explicit_mock {
            DeliveryMode::OfflineMock
        } else {
            DeliveryMode::Real
        }
    }

    fn validate_config(&self) -> Result<(), MailError> {
        validate_credential("SMTP host", &self.host)?;
        if self.port == 0 {
            return Err(MailError::ConfigError(
                "SMTP port must be greater than zero".to_string(),
            ));
        }
        if let Some(username) = self.username.as_deref() {
            validate_credential("SMTP username", username)?;
        }
        if let Some(password) = self.password.as_deref() {
            validate_credential("SMTP password", password)?;
        }
        // A lone username or password is a misconfiguration (for example an
        // unmounted secret), never a reason to fall back to the offline mock.
        let username = present_credential(self.username.as_deref());
        let password = present_credential(self.password.as_deref());
        if self.delivery_mode() == DeliveryMode::Real && username.is_some() != password.is_some() {
            return Err(MailError::ConfigError(
                "SMTP username and password must both be set for authenticated delivery, or both be absent for an unauthenticated relay"
                    .to_string(),
            ));
        }
        Ok(())
    }
}

/// Treats an empty or blank credential as absent.
#[cfg(feature = "mail-smtp")]
fn present_credential(value: Option<&str>) -> Option<&str> {
    value.filter(|value| !value.trim().is_empty())
}

#[cfg(feature = "mail-smtp")]
#[async_trait]
impl MailDriver for SmtpDriver {
    #[cfg_attr(mutants, mutants::skip)]
    async fn send(&self, message: &Message) -> Result<(), MailError> {
        use lettre::{
            AsyncSmtpTransport, AsyncTransport, Tokio1Executor,
            transport::smtp::authentication::Credentials,
        };

        self.validate_config()?;
        let prepared = DeliveryPipeline::prepare(message)?;
        let message = prepared.message();
        // The offline mock refuses every message live delivery refuses.
        DeliveryPipeline::require_due("SMTP", message)?;
        let email = build_smtp_message(message)?;
        if self.delivery_mode() == DeliveryMode::OfflineMock {
            return record_offline_delivery("smtp", message);
        }

        if let Some(pool) = &self.pool {
            return pool
                .send(self, email.envelope(), &email.formatted(), &self.opened)
                .await;
        }

        let relay = match self.tls() {
            SmtpTls::Implicit => AsyncSmtpTransport::<Tokio1Executor>::relay(&self.host),
            SmtpTls::StartTls => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&self.host),
        };
        let mut builder = relay.map_err(|_| invalid_relay())?.port(self.port);
        if self.fixture.is_some() {
            use lettre::transport::smtp::client::Tls;
            let parameters = self.tls_parameters()?;
            builder = builder.tls(match self.tls() {
                SmtpTls::Implicit => Tls::Wrapper(parameters),
                SmtpTls::StartTls => Tls::Required(parameters),
            });
        }

        if let (Some(user), Some(pass)) = (
            present_credential(self.username.as_deref()),
            present_credential(self.password.as_deref()),
        ) {
            builder = builder.credentials(Credentials::new(user.to_owned(), pass.to_owned()));
        }

        let transport = builder.build();
        self.opened.fetch_add(1, Ordering::Relaxed);
        transport.send(email).await.map_err(classify_smtp_error)?;
        Ok(())
    }
}

#[cfg(feature = "mail-smtp")]
fn invalid_relay() -> MailError {
    MailError::ConfigError("SMTP relay configuration is invalid".to_string())
}

/// How the SMTP client obtains TLS. Plaintext delivery is never used.
#[cfg(feature = "mail-smtp")]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum SmtpTls {
    /// TLS from the first byte (SMTPS), used on port 465.
    Implicit,
    /// A plaintext greeting upgraded with mandatory STARTTLS, used on every
    /// other port (25, 587, 2525 and so on).
    StartTls,
}

#[cfg(feature = "mail-smtp")]
const fn smtp_tls_for_port(port: u16) -> SmtpTls {
    if port == 465 {
        SmtpTls::Implicit
    } else {
        SmtpTls::StartTls
    }
}

#[cfg(feature = "mail-smtp")]
enum SmtpBody {
    Single(lettre::message::SinglePart),
    Multi(lettre::message::MultiPart),
}

#[cfg(feature = "mail-smtp")]
fn build_smtp_message(message: &Message) -> Result<lettre::Message, MailError> {
    use lettre::Message as LettreMessage;

    let from_addr = super::rest::required_sender(message)?;
    let mut builder = LettreMessage::builder()
        .from(
            from_addr
                .parse()
                .map_err(|error| MailError::ValidationError(format!("invalid sender: {error}")))?,
        )
        .to(message
            .to
            .parse()
            .map_err(|error| MailError::ValidationError(format!("invalid recipient: {error}")))?)
        .subject(&message.subject);
    if let Some(reply_to) = message.reply_to.as_deref() {
        builder =
            builder.reply_to(reply_to.parse().map_err(|error| {
                MailError::ValidationError(format!("invalid Reply-To: {error}"))
            })?);
    }

    if let Some(unsubscribe) = message.list_unsubscribe_header() {
        let header = lettre::message::header::HeaderName::new_from_ascii_str("List-Unsubscribe");
        builder = builder.raw_header(lettre::message::header::HeaderValue::new(
            header,
            unsubscribe,
        ));
        if message.has_one_click_unsubscribe() {
            let header =
                lettre::message::header::HeaderName::new_from_ascii_str("List-Unsubscribe-Post");
            builder = builder.raw_header(lettre::message::header::HeaderValue::new(
                header,
                "List-Unsubscribe=One-Click".to_string(),
            ));
        }
    }

    match build_smtp_body(message)? {
        SmtpBody::Single(part) => builder.singlepart(part),
        SmtpBody::Multi(part) => builder.multipart(part),
    }
    .map_err(|error| MailError::ValidationError(error.to_string()))
}

#[cfg(feature = "mail-smtp")]
fn build_smtp_body(message: &Message) -> Result<SmtpBody, MailError> {
    use lettre::message::{MultiPart, SinglePart};

    let inline: Vec<_> = message
        .attachments
        .iter()
        .filter(|attachment| attachment.is_inline())
        .collect();
    let mut content = match (&message.body_text, &message.body_html) {
        (Some(text), Some(html)) if !inline.is_empty() => {
            let related = inline.iter().try_fold(
                MultiPart::related().singlepart(SinglePart::html(html.clone())),
                |related, attachment| {
                    Ok::<_, MailError>(related.singlepart(smtp_attachment_part(attachment)?))
                },
            )?;
            SmtpBody::Multi(
                MultiPart::alternative()
                    .singlepart(SinglePart::plain(text.clone()))
                    .multipart(related),
            )
        }
        (Some(text), Some(html)) => SmtpBody::Multi(
            MultiPart::alternative()
                .singlepart(SinglePart::plain(text.clone()))
                .singlepart(SinglePart::html(html.clone())),
        ),
        (None, Some(html)) if !inline.is_empty() => SmtpBody::Multi(inline.iter().try_fold(
            MultiPart::related().singlepart(SinglePart::html(html.clone())),
            |related, attachment| {
                Ok::<_, MailError>(related.singlepart(smtp_attachment_part(attachment)?))
            },
        )?),
        (None, Some(html)) => SmtpBody::Single(SinglePart::html(html.clone())),
        (Some(text), None) => SmtpBody::Single(SinglePart::plain(text.clone())),
        (None, None) => {
            return Err(MailError::ValidationError(
                "No email body provided".to_string(),
            ));
        }
    };

    let regular: Vec<_> = message
        .attachments
        .iter()
        .filter(|attachment| !attachment.is_inline())
        .collect();
    if regular.is_empty() {
        return Ok(content);
    }

    let mut mixed = MultiPart::mixed().build();
    mixed = match content {
        SmtpBody::Single(part) => mixed.singlepart(part),
        SmtpBody::Multi(part) => mixed.multipart(part),
    };
    for attachment in regular {
        mixed = mixed.singlepart(smtp_attachment_part(attachment)?);
    }
    content = SmtpBody::Multi(mixed);
    Ok(content)
}

#[cfg(feature = "mail-smtp")]
fn smtp_attachment_part(
    attachment: &crate::attachment::Attachment,
) -> Result<lettre::message::SinglePart, MailError> {
    use lettre::message::{Attachment as LettreAttachment, header::ContentType};

    let content_type = ContentType::parse(&attachment.mime_type).map_err(|_| {
        MailError::ValidationError("attachment MIME type is invalid for SMTP".to_string())
    })?;
    let builder = match attachment.cid.as_deref() {
        Some(cid) => {
            LettreAttachment::new_inline_with_name(cid.to_string(), attachment.filename.clone())
        }
        None => LettreAttachment::new(attachment.filename.clone()),
    };
    Ok(builder.body(attachment.content.clone(), content_type))
}

#[cfg(feature = "mail-smtp")]
fn classify_smtp_error(error: lettre::transport::smtp::Error) -> MailError {
    if error.is_permanent() {
        MailError::SendError("SMTP server permanently rejected the message".to_string())
    } else if error.is_transient() {
        MailError::transport("smtp", "SMTP server returned a transient response")
    } else {
        MailError::transport("smtp", "SMTP transport failed before accepted delivery")
    }
}

#[cfg(all(test, feature = "mail-smtp"))]
mod tests {
    use super::build_smtp_message;
    use crate::{DeliveryPipeline, MailError, Message};

    #[test]
    fn smtp_mime_nests_alternative_related_and_mixed_parts() {
        let message = Message::new()
            .to("alice@example.com")
            .from("sender@example.com")
            .subject("MIME contract")
            .html("<p>Hello</p><img src=\"cid:brand_logo\">")
            .text("Hello")
            .attach_cid("brand_logo", "logo.png", vec![0, 255, 1, 254], "image/png")
            .attach_bytes(
                "terms.bin",
                vec![2, 253, 3, 252],
                "application/octet-stream",
            );
        let prepared = DeliveryPipeline::prepare(&message).expect("valid message");
        let formatted = String::from_utf8_lossy(
            &build_smtp_message(prepared.message())
                .expect("valid MIME")
                .formatted(),
        )
        .into_owned();

        assert!(formatted.contains("Content-Type: multipart/mixed"));
        assert!(formatted.contains("Content-Type: multipart/alternative"));
        assert!(formatted.contains("Content-Type: multipart/related"));
        assert!(formatted.contains("Content-ID: <brand_logo>"));
        assert!(formatted.contains("Content-Disposition: inline; filename=\"logo.png\""));
        assert!(formatted.contains("Content-Disposition: attachment; filename=\"terms.bin\""));
        assert_eq!(
            formatted
                .matches("Content-Transfer-Encoding: base64")
                .count(),
            2
        );
        assert!(formatted.contains("AP8B/g=="));
        assert!(formatted.contains("Av0D/A=="));
    }

    #[test]
    fn smtp_builder_rejects_a_missing_body_without_panicking() {
        let message = Message::new()
            .to("alice@example.com")
            .from("sender@example.com")
            .subject("No body");
        assert!(matches!(
            build_smtp_message(&message),
            Err(MailError::ValidationError(message)) if message == "No email body provided"
        ));
    }
}

#[cfg(all(test, feature = "mail-smtp"))]
#[path = "smtp_tests.rs"]
mod contract_tests;

#[cfg(all(test, feature = "mail-smtp"))]
#[path = "smtp/relay_fixture.rs"]
mod relay_fixture;
#[cfg(all(test, feature = "mail-smtp"))]
#[path = "smtp/reply_tests.rs"]
mod reply_tests;
#[cfg(all(test, feature = "mail-smtp"))]
#[path = "smtp/reuse_tests.rs"]
mod reuse_tests;

/// Placeholder SMTP driver if Cargo feature is not enabled
#[cfg(not(feature = "mail-smtp"))]
pub struct SmtpDriver;

#[cfg(not(feature = "mail-smtp"))]
#[cfg_attr(mutants, mutants::skip)]
#[async_trait]
impl MailDriver for SmtpDriver {
    async fn send(&self, _message: &Message) -> Result<(), MailError> {
        Err(MailError::ConfigError(
            "SMTP mailer driver requires the 'mail-smtp' Cargo feature to be enabled".to_string(),
        ))
    }
}
