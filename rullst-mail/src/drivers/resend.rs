// src/drivers/resend.rs — Resend HTTP REST API driver with RFC 8058 headers.

use super::traits::MailDriver;
use super::{DeliveryMode, credential_mode};
use crate::error::MailError;
use crate::message::Message;
use crate::mock::{record_offline_delivery, validate_credential};
use crate::pipeline::DeliveryPipeline;
use async_trait::async_trait;
use std::time::Duration;

/// Furthest ahead Resend accepts `scheduled_at`: "Emails can be scheduled up
/// to 30 days in advance" (<https://resend.com/docs/dashboard/emails/schedule-email>).
/// Later schedules need a durable Rullst queue. 30 days are 720 hours.
const MAX_PROVIDER_SCHEDULE: jiff::SignedDuration = jiff::SignedDuration::from_hours(720);

/// Pauses before a request is repeated while Resend still handles an earlier
/// one with the same delivery ID.
const IN_PROGRESS_PAUSES: [Duration; 2] = [Duration::from_secs(1), Duration::from_secs(3)];

/// A Resend HTTP REST API driver
#[non_exhaustive]
pub struct ResendDriver {
    /// Resend API token.
    pub api_key: String,
}

impl ResendDriver {
    /// Creates a driver after validating the credential's structural safety.
    pub fn try_new(api_key: impl Into<String>) -> Result<Self, MailError> {
        let api_key = api_key.into();
        validate_credential("Resend API key", &api_key)?;
        Ok(Self { api_key })
    }

    /// Returns whether delivery will use the provider or the offline mock fallback.
    pub fn delivery_mode(&self) -> DeliveryMode {
        credential_mode(&self.api_key)
    }
}

#[async_trait]
impl MailDriver for ResendDriver {
    async fn send(&self, message: &Message) -> Result<(), MailError> {
        self.send_request(message, None).await
    }

    async fn send_with_delivery_id(
        &self,
        message: &Message,
        delivery_id: &str,
    ) -> Result<(), MailError> {
        super::traits::validate_delivery_id(delivery_id)?;
        self.send_request(message, Some(delivery_id)).await
    }

    async fn send_for_tenant_with_delivery_id(
        &self,
        tenant_id: &str,
        message: &Message,
        delivery_id: &str,
    ) -> Result<(), MailError> {
        super::traits::validate_delivery_id(delivery_id)?;
        let prepared = DeliveryPipeline::prepare_for_tenant(tenant_id, message)?;
        self.send_request(prepared.message(), Some(delivery_id))
            .await
    }
}

impl ResendDriver {
    async fn send_request(
        &self,
        message: &Message,
        delivery_id: Option<&str>,
    ) -> Result<(), MailError> {
        validate_credential("Resend API key", &self.api_key)?;
        let prepared = DeliveryPipeline::prepare(message)?;
        let message = prepared.message();
        // The offline mock refuses every message live delivery refuses.
        if message.send_at.as_ref().is_some_and(|send_at| {
            send_at.duration_since(jiff::Timestamp::now()) > MAX_PROVIDER_SCHEDULE
        }) {
            return Err(MailError::ConfigError(
                "Resend schedules delivery at most 30 days ahead; initialize a durable Rullst queue for later delivery"
                    .to_string(),
            ));
        }
        let from_addr = super::rest::required_sender(message)?;
        if self.delivery_mode() == DeliveryMode::OfflineMock {
            return record_offline_delivery("resend", message);
        }

        let request = super::http::client()?
            .post("https://api.resend.com/emails")
            .bearer_auth(&self.api_key)
            .json(&payload(message, from_addr));
        post(request, delivery_id, &IN_PROGRESS_PAUSES).await
    }
}

/// Posts the message, and again after each pause while Resend reports that an
/// earlier request with this delivery ID is still running, as its error
/// reference asks. The ID makes that safe: Resend answers for the earlier
/// request once it is done.
async fn post(
    request: reqwest::RequestBuilder,
    delivery_id: Option<&str>,
    pauses: &[Duration],
) -> Result<(), MailError> {
    let request = match delivery_id {
        Some(delivery_id) => request.header("Idempotency-Key", delivery_id),
        None => return attempt(request, false).await,
    };
    for pause in pauses {
        let Some(repeat) = request.try_clone() else {
            break;
        };
        match attempt(repeat, true).await {
            Err(MailError::DeliveryInProgress { .. }) => tokio::time::sleep(*pause).await,
            settled => return settled,
        }
    }
    attempt(request, true).await
}

async fn attempt(request: reqwest::RequestBuilder, identified: bool) -> Result<(), MailError> {
    let mut response = request
        .send()
        .await
        .map_err(|_| MailError::transport("resend", "request failed before response"))?;
    if response.status().is_success() {
        return Ok(());
    }
    // Several errors share this status; their documented names tell them apart.
    if identified && response.status() == reqwest::StatusCode::CONFLICT {
        let body = crate::error::bounded_error_body("resend", &mut response).await?;
        let named = |name: &[u8]| body.windows(name.len()).any(|part| part == name);
        if named(b"concurrent_idempotent_requests") {
            return Err(MailError::DeliveryInProgress { provider: "resend" });
        }
        let detail = if named(b"invalid_idempotent_request") {
            "the delivery ID was used with other contents in the last 24 hours"
        } else {
            "provider response body omitted [REDACTED]"
        };
        return Err(MailError::from_provider_response(
            "resend", 409, detail, None,
        ));
    }
    Err(crate::error::provider_http_error("resend", response).await)
}

/// The Resend `POST /emails` body of a pipeline-validated message.
fn payload(message: &Message, from_addr: &str) -> serde_json::Value {
    let mut body = serde_json::json!({
        "to": message.to,
        "from": from_addr,
        "subject": message.subject,
    });

    if let Some(ref reply_to) = message.reply_to {
        body["reply_to"] = serde_json::json!(reply_to);
    }
    if let Some(ref html) = message.body_html {
        body["html"] = serde_json::json!(html);
    }
    if let Some(ref text) = message.body_text {
        body["text"] = serde_json::json!(text);
    }
    if let Some(ref send_at) = message.send_at {
        body["scheduled_at"] =
            serde_json::json!(rullst_core::rfc3339::format_with_offset(*send_at, 0));
    }
    if !message.attachments.is_empty() {
        let attachments_json: Vec<_> = message
            .attachments
            .iter()
            .map(|att| {
                let mut obj = serde_json::json!({
                    "filename": att.filename,
                    "content": att.to_base64(),
                });
                if let Some(ref cid) = att.cid {
                    obj["content_id"] = serde_json::json!(cid);
                }
                obj
            })
            .collect();
        body["attachments"] = serde_json::json!(attachments_json);
    }
    if let Some(unsub) = message.list_unsubscribe_header() {
        let mut headers_obj = serde_json::json!({
            "List-Unsubscribe": unsub
        });
        if message.has_one_click_unsubscribe() {
            headers_obj["List-Unsubscribe-Post"] = serde_json::json!("List-Unsubscribe=One-Click");
        }
        body["headers"] = headers_obj;
    }
    body
}

#[cfg(test)]
#[path = "resend_conflict_tests.rs"]
mod conflict_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payload_carries_reply_to_and_unsubscribe_headers() {
        let message = Message::new()
            .to("user@example.com")
            .subject("Contact")
            .text("body")
            .reply_to("Visitor <visitor@example.com>")
            .unsubscribe_url("https://example.com/unsubscribe");
        let body = payload(&message, "site@example.com");
        assert_eq!(body["from"], "site@example.com");
        assert_eq!(body["reply_to"], "Visitor <visitor@example.com>");
        assert_eq!(
            body["headers"]["List-Unsubscribe-Post"],
            "List-Unsubscribe=One-Click"
        );
        let without = payload(
            &Message::new().to("user@example.com").text("b"),
            "s@example.com",
        );
        assert!(without.get("reply_to").is_none());
        assert!(without.get("attachments").is_none());
        assert!(without.get("headers").is_none());
        assert!(without.get("scheduled_at").is_none());
        assert_eq!(without["text"], "b");
        assert!(without.get("html").is_none());

        let at = jiff::Timestamp::now() + jiff::SignedDuration::from_hours(24);
        let rich = payload(
            &Message::new()
                .to("user@example.com")
                .html(r#"<img src="cid:logo">"#)
                .attach_bytes("a.txt", b"hi".to_vec(), "text/plain")
                .attach_cid("logo", "logo.png", b"png".to_vec(), "image/png")
                .unsubscribe_url("http://example.com/unsubscribe")
                .send_at(at),
            "s@example.com",
        );
        assert_eq!(rich["attachments"][0]["filename"], "a.txt");
        assert_eq!(rich["attachments"][0]["content"], "aGk=");
        assert!(rich["attachments"][0].get("content_id").is_none());
        assert_eq!(rich["attachments"][1]["content_id"], "logo");
        assert_eq!(
            rich["scheduled_at"],
            rullst_core::rfc3339::format_with_offset(at, 0)
        );
        assert!(
            rich["html"]
                .as_str()
                .is_some_and(|html| html.contains("cid:logo"))
        );
        assert!(rich["headers"].get("List-Unsubscribe-Post").is_none());
        assert_eq!(
            rich["headers"]["List-Unsubscribe"],
            "<http://example.com/unsubscribe>"
        );
    }

    /// A test with a `mock_*` key refuses what live delivery refuses, before
    /// anything is captured.
    #[tokio::test]
    async fn offline_mock_refuses_what_live_delivery_refuses() {
        let driver = ResendDriver::try_new("mock_resend").unwrap();
        let message = Message::new()
            .to("owner@example.com")
            .from("site@example.com")
            .subject("resend offline refusal")
            .text("body");
        let unsigned = Message {
            from: None,
            ..message.clone()
        };
        assert!(matches!(
            driver.send(&unsigned).await,
            Err(MailError::ConfigError(text)) if text.contains("verified sender")
        ));
        let hours = |hours| jiff::Timestamp::now() + jiff::SignedDuration::from_hours(hours);
        assert!(matches!(
            driver.send(&message.clone().send_at(hours(721))).await,
            Err(MailError::ConfigError(text)) if text.contains("30 days")
        ));
        // Resend schedules up to 30 days ahead, so the mock captures this one.
        let scheduled = message.clone().subject("resend offline schedule");
        driver.send(&scheduled.send_at(hours(719))).await.unwrap();
        let subjects: Vec<String> = crate::drivers::OfflineMailMock::deliveries()
            .unwrap()
            .into_iter()
            .map(|delivery| delivery.message.subject)
            .collect();
        assert!(subjects.iter().any(|s| s == "resend offline schedule"));
        assert!(!subjects.iter().any(|s| s == "resend offline refusal"));
    }

    #[tokio::test]
    async fn offline_mock_keeps_the_reply_to() {
        let driver = ResendDriver::try_new("mock_resend").unwrap();
        let message = Message::new()
            .to("owner@example.com")
            .from("site@example.com")
            .subject("reply-to offline fixture")
            .text("body")
            .reply_to("ana@example.com");
        driver.send(&message).await.unwrap();
        let deliveries = crate::drivers::OfflineMailMock::deliveries().unwrap();
        assert!(deliveries.iter().any(|delivery| {
            delivery.message.subject == "reply-to offline fixture"
                && delivery.message.reply_to.as_deref() == Some("ana@example.com")
        }));
    }
}
