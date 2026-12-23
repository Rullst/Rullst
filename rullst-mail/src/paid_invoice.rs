//! Payment-bound invoice delivery with a native PDF attachment.

use crate::{DeliveryPipeline, Mail, MailDriver, MailError, Message, PreparedMessage};
use rullst_capital::PaidInvoice;

/// A pipeline-validated invoice message bound to final payment evidence.
///
/// The stable delivery key lets the application atomically claim its own
/// durable outbox record before calling [`Self::send`]. Rullst Mail is
/// at-least-once and does not claim distributed exactly-once provider delivery.
#[derive(Clone)]
pub struct PaidInvoiceDelivery {
    delivery_key: String,
    deduplicated: bool,
    prepared: PreparedMessage,
}

impl std::fmt::Debug for PaidInvoiceDelivery {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PaidInvoiceDelivery")
            .field("delivery_key", &self.delivery_key)
            .field("recipient", &"[REDACTED]")
            .field("subject", &self.prepared.message().subject)
            .field(
                "attachment_count",
                &self.prepared.message().attachments.len(),
            )
            .finish()
    }
}

impl PaidInvoiceDelivery {
    /// Renders HTML and PDF, attaches the document and runs the mail pre-flight pipeline.
    ///
    /// The subject is the invoice's title label and ID (`Invoice INV-42`, or
    /// `Recibo INV-42` for an invoice with Portuguese or Spanish labels) and
    /// the PDF is named after the title (`invoice-<key>.pdf`,
    /// `recibo-<key>.pdf`); [`Self::subject`] and [`Self::filename`] replace
    /// them.
    pub fn prepare(paid: &PaidInvoice) -> Result<Self, MailError> {
        let invoice = paid.invoice();
        let html = invoice.try_generate_html().map_err(capital_error)?;
        let pdf = invoice.generate_pdf().map_err(capital_error)?;
        let filename = format!(
            "{}-{}.pdf",
            file_stem(&invoice.labels.title),
            short_key(paid.delivery_key())?
        );
        let message = Message::new()
            .to(&invoice.customer_email)
            .subject(format!("{} {}", invoice.labels.title, invoice.invoice_id))
            .html(html)
            .attach_bytes(filename, pdf, "application/pdf");
        let prepared = DeliveryPipeline::prepare(&message)?;
        Ok(Self {
            delivery_key: paid.delivery_key().to_string(),
            deduplicated: false,
            prepared,
        })
    }

    /// Sets the application-owned verified sender and re-runs the pre-flight
    /// pipeline, which rejects a header-breaking or malformed address.
    ///
    /// Real providers require a sender from a verified domain, and no
    /// transport invents one: without a sender, a provider's driver passed to
    /// [`Self::send_with`] fails with [`MailError::ConfigError`], while
    /// [`Self::send`] and
    /// [`Self::send_for_tenant`] go through the Mail facade, which uses its
    /// default sender (`MAIL_FROM`, or `from` in `[mail]` of `Rullst.toml`).
    /// New in 13.0.
    pub fn from(self, sender: impl Into<String>) -> Result<Self, MailError> {
        let mut message = self.prepared.into_message();
        message.from = Some(sender.into());
        Ok(Self {
            prepared: DeliveryPipeline::prepare(&message)?,
            ..self
        })
    }

    /// Replaces the subject and re-runs the pre-flight pipeline, which
    /// rejects a header-breaking value. Since 13.0.0-alpha.5.
    pub fn subject(self, subject: impl Into<String>) -> Result<Self, MailError> {
        let mut message = self.prepared.into_message();
        message.subject = subject.into();
        Ok(Self {
            prepared: DeliveryPipeline::prepare(&message)?,
            ..self
        })
    }

    /// Replaces the PDF attachment's file name, a basename ending in `.pdf`,
    /// and re-runs the pre-flight pipeline. Since 13.0.0-alpha.5.
    pub fn filename(self, filename: impl Into<String>) -> Result<Self, MailError> {
        let filename = filename.into();
        if !filename
            .get(filename.len().saturating_sub(4)..)
            .is_some_and(|extension| extension.eq_ignore_ascii_case(".pdf"))
        {
            return Err(MailError::ValidationError(
                "paid invoice file name must end in .pdf".to_string(),
            ));
        }
        let mut message = self.prepared.into_message();
        for attachment in &mut message.attachments {
            attachment.filename.clone_from(&filename);
        }
        Ok(Self {
            prepared: DeliveryPipeline::prepare(&message)?,
            ..self
        })
    }

    /// Sends [`Self::delivery_key`] to the provider as the delivery ID, so
    /// Resend delivers this invoice once in 24 hours however often the
    /// application sends it. Since 13.1.
    ///
    /// Without it each call is its own delivery, as a "send my receipt again"
    /// button needs: with it, Resend answers such a second call with success
    /// and delivers nothing. Resend refuses the key with other contents, so
    /// send the same rendered delivery again rather than a changed one. Other
    /// built-in providers ignore the ID and stay at-least-once.
    pub fn deduplicated(self) -> Self {
        Self {
            deduplicated: true,
            ..self
        }
    }

    fn delivery_id(&self) -> Option<String> {
        self.deduplicated.then(|| self.delivery_key.clone())
    }

    /// Stable non-secret key for the application's durable delivery outbox.
    pub fn delivery_key(&self) -> &str {
        &self.delivery_key
    }

    /// Returns the sanitized, pipeline-validated message.
    pub fn message(&self) -> &Message {
        self.prepared.message()
    }

    /// Sends immediately or enqueues through the globally configured Mail facade.
    ///
    /// Persist and atomically claim [`Self::delivery_key`] in a durable outbox
    /// before this call when retries or multiple application instances are possible.
    pub async fn send(&self) -> Result<(), MailError> {
        let message = self.prepared.message().clone();
        Mail::dispatch(None, message, self.delivery_id()).await
    }

    /// Sends synchronously through an explicit statically dispatched driver.
    pub async fn send_with<D: MailDriver>(&self, driver: &D) -> Result<(), MailError> {
        let message = self.prepared.message();
        match self.delivery_id() {
            Some(delivery_id) => driver.send_with_delivery_id(message, &delivery_id).await,
            None => driver.send(message).await,
        }
    }

    /// Sends or enqueues through the tenant-aware Mail facade.
    pub async fn send_for_tenant(&self, tenant_id: impl Into<String>) -> Result<(), MailError> {
        let message = self.prepared.message().clone();
        Mail::dispatch(Some(tenant_id.into()), message, self.delivery_id()).await
    }
}

fn capital_error(error: rullst_capital::CapitalError) -> MailError {
    MailError::ValidationError(format!("paid invoice could not be rendered: {error}"))
}

/// The lowercase ASCII words of the title (`Recibo` → `recibo`), or `invoice`.
fn file_stem(title: &str) -> String {
    let mut stem = String::with_capacity(title.len());
    for character in title.chars() {
        if character.is_ascii_alphanumeric() {
            stem.push(character.to_ascii_lowercase());
        } else if !stem.is_empty() && !stem.ends_with('-') {
            stem.push('-');
        }
    }
    let stem = stem.trim_end_matches('-');
    if stem.is_empty() {
        "invoice".to_string()
    } else {
        stem.to_string()
    }
}

fn short_key(value: &str) -> Result<&str, MailError> {
    value
        .strip_prefix("paid_invoice_")
        .and_then(|digest| digest.get(..24))
        .filter(|digest| digest.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .ok_or_else(|| {
            MailError::ValidationError("paid invoice delivery key is invalid".to_string())
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MemoryDriver;
    use rullst_capital::{ChargeReceipt, ChargeStatus, Invoice, InvoiceLocale};

    fn invoice() -> Invoice {
        Invoice::new(
            "INV-2026-42",
            "owner@example.com",
            jiff::Timestamp::now(),
            "BRL",
        )
        .with_item("Serviço de hospedagem", 4_990)
    }

    fn paid_invoice(status: ChargeStatus) -> Result<PaidInvoice, rullst_capital::CapitalError> {
        bound(invoice(), status)
    }

    fn bound(
        invoice: Invoice,
        status: ChargeStatus,
    ) -> Result<PaidInvoice, rullst_capital::CapitalError> {
        let receipt = ChargeReceipt::from_verified_provider_response(
            "fixture",
            "charge_42",
            status,
            4_990,
            "brl",
            "owner@example.com",
        )?;
        invoice.bind_succeeded_charge(&receipt)
    }

    #[test]
    fn prepares_validated_html_and_native_pdf_from_final_payment() {
        let paid = paid_invoice(ChargeStatus::Succeeded).expect("paid invoice");
        let delivery = PaidInvoiceDelivery::prepare(&paid).expect("prepared delivery");
        assert_eq!(delivery.delivery_key(), paid.delivery_key());
        assert_eq!(delivery.message().to, "owner@example.com");
        assert_eq!(delivery.message().attachments.len(), 1);
        let attachment = &delivery.message().attachments[0];
        assert_eq!(attachment.mime_type, "application/pdf");
        assert!(attachment.filename.starts_with("invoice-"));
        assert!(attachment.content.starts_with(b"%PDF-"));
        assert!(
            delivery
                .message()
                .body_html
                .as_deref()
                .is_some_and(|body| body.contains("Serviço de hospedagem"))
        );
        assert!(!format!("{delivery:?}").contains("owner@example.com"));
        assert!(!format!("{delivery:?}").contains("%PDF-"));
    }

    #[test]
    fn subject_and_file_name_follow_the_invoice_labels() {
        let english = PaidInvoiceDelivery::prepare(&paid_invoice(ChargeStatus::Succeeded).unwrap())
            .expect("prepared delivery");
        assert_eq!(english.message().subject, "Invoice INV-2026-42");
        let name = &english.message().attachments[0].filename;
        assert!(
            name.starts_with("invoice-") && name.ends_with(".pdf"),
            "{name}"
        );
        assert_eq!(name.len(), "invoice-".len() + 24 + ".pdf".len());

        let receipt = bound(
            invoice().with_locale(InvoiceLocale::PtBr),
            ChargeStatus::Succeeded,
        )
        .expect("paid receipt");
        let delivery = PaidInvoiceDelivery::prepare(&receipt).expect("prepared receipt");
        assert_eq!(delivery.message().subject, "Recibo INV-2026-42");
        assert!(
            delivery.message().attachments[0]
                .filename
                .starts_with("recibo-")
        );
        assert!(
            delivery
                .message()
                .body_html
                .as_deref()
                .is_some_and(|body| body.contains("Recebido de"))
        );
    }

    #[test]
    fn subject_and_file_name_can_be_replaced_and_are_validated() {
        let delivery =
            PaidInvoiceDelivery::prepare(&paid_invoice(ChargeStatus::Succeeded).unwrap())
                .expect("prepared delivery");
        let key = delivery.delivery_key().to_string();
        let changed = delivery
            .clone()
            .subject("Seu recibo da aula")
            .and_then(|delivery| delivery.filename("recibo-aula.PDF"))
            .expect("valid subject and file name");
        assert_eq!(changed.message().subject, "Seu recibo da aula");
        assert_eq!(changed.message().attachments[0].filename, "recibo-aula.PDF");
        assert_eq!(changed.delivery_key(), key);
        assert!(
            changed.message().attachments[0]
                .content
                .starts_with(b"%PDF-")
        );

        assert!(
            delivery
                .clone()
                .subject("Receipt\r\nBcc: other@example.com")
                .is_err()
        );
        for invalid in [
            "receipt.txt",
            "pdf",
            "../receipt.pdf",
            "a/b.pdf",
            ".pdf\u{1}",
        ] {
            assert!(
                matches!(
                    delivery.clone().filename(invalid),
                    Err(MailError::ValidationError(_))
                ),
                "{invalid}"
            );
        }
        assert!(delivery.filename("x.pdf").is_ok());
    }

    #[test]
    fn file_stems_keep_ascii_words_of_the_title() {
        assert_eq!(file_stem("Invoice"), "invoice");
        assert_eq!(file_stem("Recibo"), "recibo");
        assert_eq!(file_stem("Tax Receipt 2026"), "tax-receipt-2026");
        assert_eq!(file_stem("  Nota de débito! "), "nota-de-d-bito");
        assert_eq!(file_stem("Квитанция"), "invoice");
        assert_eq!(file_stem(""), "invoice");
    }

    #[test]
    fn non_final_payment_cannot_reach_the_delivery_builder() {
        for status in [ChargeStatus::Processing, ChargeStatus::Mock] {
            assert!(paid_invoice(status).is_err());
        }
    }

    #[tokio::test]
    async fn verified_sender_is_validated_and_delivered() {
        let paid = paid_invoice(ChargeStatus::Succeeded).expect("paid invoice");
        let delivery = PaidInvoiceDelivery::prepare(&paid).expect("prepared delivery");
        assert!(delivery.message().from.is_none());
        for invalid in [
            "billing@example.com\r\nBcc: other@example.com",
            "not-an-address",
        ] {
            assert!(delivery.clone().from(invalid).is_err());
        }
        let delivery = delivery
            .from("billing@example.com")
            .expect("verified sender");
        assert_eq!(delivery.delivery_key(), paid.delivery_key());
        let (driver, messages) = MemoryDriver::isolated();
        delivery.send_with(&driver).await.expect("offline delivery");
        let messages = messages.lock().expect("message store");
        assert_eq!(messages[0].from.as_deref(), Some("billing@example.com"));
        assert!(messages[0].attachments[0].content.starts_with(b"%PDF-"));
    }

    #[tokio::test]
    async fn explicit_driver_receives_the_pdf_delivery() {
        let paid = paid_invoice(ChargeStatus::Succeeded).expect("paid invoice");
        let delivery = PaidInvoiceDelivery::prepare(&paid).expect("prepared delivery");
        let (driver, messages) = MemoryDriver::isolated();
        delivery.send_with(&driver).await.expect("offline delivery");
        let messages = messages.lock().expect("message store");
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].attachments.len(), 1);
        assert!(messages[0].attachments[0].content.starts_with(b"%PDF-"));
    }

    #[tokio::test]
    async fn only_a_deduplicated_delivery_passes_its_key_to_the_provider() {
        #[derive(Clone, Default)]
        struct Routes(std::sync::Arc<std::sync::Mutex<Vec<String>>>);
        #[async_trait::async_trait]
        impl MailDriver for Routes {
            async fn send(&self, _: &Message) -> Result<(), MailError> {
                self.0.lock().expect("routes").push("plain".to_string());
                Ok(())
            }
            async fn send_with_delivery_id(&self, _: &Message, id: &str) -> Result<(), MailError> {
                self.0.lock().expect("routes").push(id.to_string());
                Ok(())
            }
        }
        let paid = paid_invoice(ChargeStatus::Succeeded).expect("paid invoice");
        let plain = PaidInvoiceDelivery::prepare(&paid).expect("prepared delivery");
        let key = plain.delivery_key().to_string();
        let once = plain
            .clone()
            .deduplicated()
            .subject("Receipt")
            .expect("subject");

        let _lock = crate::facade::MAIL_ENV_LOCK.lock().await;
        let routes = Routes::default();
        Mail::set_driver(Box::new(routes.clone()));
        let mut sent = Vec::new();
        for delivery in [&plain, &once] {
            sent.push(delivery.send_with(&routes).await);
            sent.push(delivery.send().await);
            sent.push(delivery.send_for_tenant("tenant_acme").await);
        }
        Mail::reset_driver();
        assert!(sent.iter().all(Result::is_ok), "{sent:?}");
        // The default tenant route with an identity falls back to `send`.
        let expected = ["plain", "plain", "plain", &key, &key, "plain"];
        assert_eq!(*routes.0.lock().expect("routes"), expected);
    }

    #[tokio::test]
    async fn facade_sends_reach_the_configured_driver_and_debug_is_minimized() {
        let paid = paid_invoice(ChargeStatus::Succeeded).expect("paid invoice");
        let delivery = PaidInvoiceDelivery::prepare(&paid).expect("prepared delivery");
        assert_eq!(
            format!("{delivery:?}"),
            format!(
                "PaidInvoiceDelivery {{ delivery_key: {:?}, recipient: \"[REDACTED]\", \
                 subject: \"Invoice INV-2026-42\", attachment_count: 1 }}",
                paid.delivery_key()
            )
        );

        let _lock = crate::facade::MAIL_ENV_LOCK.lock().await;
        let (driver, messages) = MemoryDriver::isolated();
        Mail::set_driver(Box::new(driver));
        let plain = delivery.send().await;
        let tenant = delivery.send_for_tenant("tenant_acme").await;
        Mail::reset_driver();
        plain.expect("facade delivery");
        tenant.expect("tenant facade delivery");
        assert_eq!(messages.lock().expect("message store").len(), 2);
    }
}
