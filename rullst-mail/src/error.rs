// src/error.rs — Core error definitions for rullst-mail.

use std::time::Duration;

/// Operational disposition used by retry, failover, and telemetry policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum MailFailureClass {
    /// The same message/configuration must not be retried against another provider.
    Permanent,
    /// An availability failure: the same message may be retried later.
    ///
    /// [`MailError::is_failover_eligible`] decides separately whether another
    /// provider may receive it; fail-closed guard outcomes never fail over.
    Transient,
    /// The provider explicitly asked the sender to slow down.
    RateLimited,
}

impl MailFailureClass {
    /// Stable low-cardinality label suitable for telemetry fields.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Permanent => "permanent",
            Self::Transient => "transient",
            Self::RateLimited => "rate_limited",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
/// Errors that can occur during mail operations.
#[non_exhaustive]
pub enum MailError {
    /// Configuration errors (e.g. missing API keys).
    ConfigError(String),
    /// Errors occurred while sending the message.
    SendError(String),
    /// Errors related to the driver backend itself.
    DriverError(String),
    /// A message or tenant context failed the mandatory pre-flight checks.
    ValidationError(String),
    /// The provider returned a typed non-rate-limit HTTP response.
    ProviderResponse {
        /// Stable provider label.
        provider: &'static str,
        /// HTTP response status.
        status: u16,
        /// Operational detail; official HTTP adapters omit provider response bodies.
        message: String,
    },
    /// The provider could not be reached or its transport failed before a response.
    TransportError {
        /// Stable provider/transport label.
        provider: &'static str,
        /// Operational detail; official adapters use a bounded non-secret value.
        message: String,
    },
    /// The provider rejected delivery because its current rate budget was exhausted.
    RateLimited {
        /// Stable provider label.
        provider: &'static str,
        /// Operational detail; official HTTP adapters omit provider response bodies.
        message: String,
        /// Delta-seconds `Retry-After`, capped at one day when supplied.
        retry_after: Option<Duration>,
    },
    /// The provider is still handling an earlier request with the same
    /// delivery ID, so whether that one succeeds is not known yet (13.1).
    ///
    /// Classified as transient so a caller retries later with the same ID,
    /// but never failover eligible: another provider would send a second copy
    /// if the earlier request succeeds.
    DeliveryInProgress {
        /// Stable provider label.
        provider: &'static str,
    },
    /// Delivery was blocked before transport by authoritative suppression state.
    SuppressedRecipient {
        /// Stable reason label; the recipient address is deliberately omitted.
        reason: &'static str,
    },
    /// Suppression state could not be checked, so delivery failed closed.
    ///
    /// Classified as transient so a caller retries later, but never failover
    /// eligible: another provider must not receive an unchecked recipient.
    SuppressionUnavailable,
    /// An attachment was rejected before any transport received it.
    AttachmentRejected {
        /// Stable reason label; filename and content are deliberately omitted.
        reason: &'static str,
    },
    /// Attachment inspection could not complete, so delivery failed closed.
    ///
    /// Classified as transient so a caller retries later, but never failover
    /// eligible: another provider must not receive uninspected attachments.
    AttachmentInspectionUnavailable,
}

impl MailError {
    /// Classifies the error for deterministic failover and retry decisions.
    pub const fn failure_class(&self) -> MailFailureClass {
        match self {
            Self::TransportError { .. }
            | Self::DriverError(_)
            | Self::DeliveryInProgress { .. }
            | Self::SuppressionUnavailable
            | Self::AttachmentInspectionUnavailable => MailFailureClass::Transient,
            Self::RateLimited { .. } => MailFailureClass::RateLimited,
            Self::ProviderResponse { status, .. } if *status >= 500 => MailFailureClass::Transient,
            Self::ConfigError(_)
            | Self::SendError(_)
            | Self::ValidationError(_)
            | Self::SuppressedRecipient { .. }
            | Self::AttachmentRejected { .. }
            | Self::ProviderResponse { .. } => MailFailureClass::Permanent,
        }
    }

    /// Returns whether another provider may safely receive this already validated message.
    ///
    /// Suppression and attachment-inspection outages are retryable but not
    /// eligible: the guard that failed closed may not wrap the next provider.
    /// Neither is a delivery that this provider may still complete.
    pub const fn is_failover_eligible(&self) -> bool {
        !matches!(
            self,
            Self::SuppressionUnavailable
                | Self::AttachmentInspectionUnavailable
                | Self::DeliveryInProgress { .. }
        ) && matches!(
            self.failure_class(),
            MailFailureClass::Transient | MailFailureClass::RateLimited
        )
    }

    /// Returns a bounded provider response error with typed HTTP classification.
    pub fn from_provider_response(
        provider: &'static str,
        status: u16,
        message: impl Into<String>,
        retry_after: Option<Duration>,
    ) -> Self {
        let message = bounded_message(message.into());
        if status == 429 {
            Self::RateLimited {
                provider,
                message,
                retry_after,
            }
        } else {
            Self::ProviderResponse {
                provider,
                status,
                message,
            }
        }
    }

    /// Returns a bounded transient transport failure without exposing raw client errors.
    pub fn transport(provider: &'static str, message: impl Into<String>) -> Self {
        Self::TransportError {
            provider,
            message: bounded_message(message.into()),
        }
    }

    /// Returns the provider retry delay when a bounded delta-seconds value was supplied.
    pub const fn retry_after(&self) -> Option<Duration> {
        match self {
            Self::RateLimited { retry_after, .. } => *retry_after,
            _ => None,
        }
    }
}

impl std::fmt::Display for MailError {
    #[cfg_attr(mutants, mutants::skip)]
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MailError::ConfigError(err) => write!(f, "Configuration error: {}", err),
            MailError::SendError(err) => write!(f, "Send error: {}", err),
            MailError::DriverError(err) => write!(f, "Driver error: {}", err),
            MailError::ValidationError(err) => write!(f, "Validation error: {}", err),
            MailError::ProviderResponse {
                provider,
                status,
                message,
            } => write!(f, "{provider} rejected mail with HTTP {status}: {message}"),
            MailError::TransportError { provider, message } => {
                write!(f, "{provider} transport error: {message}")
            }
            MailError::RateLimited {
                provider,
                message,
                retry_after,
            } => {
                write!(f, "{provider} rate limit: {message}")?;
                if let Some(delay) = retry_after {
                    write!(f, " (retry after {}s)", delay.as_secs())?;
                }
                Ok(())
            }
            MailError::DeliveryInProgress { provider } => {
                write!(
                    f,
                    "{provider} is still handling an earlier request with this delivery ID"
                )
            }
            MailError::SuppressedRecipient { reason } => {
                write!(f, "Recipient is suppressed ({reason})")
            }
            MailError::SuppressionUnavailable => {
                write!(f, "Suppression state is unavailable; delivery blocked")
            }
            MailError::AttachmentRejected { reason } => {
                write!(f, "Attachment rejected before delivery ({reason})")
            }
            MailError::AttachmentInspectionUnavailable => {
                write!(f, "Attachment inspection is unavailable; delivery blocked")
            }
        }
    }
}

impl std::error::Error for MailError {}

const MAX_ERROR_MESSAGE_LEN: usize = 4_096;

fn bounded_message(mut message: String) -> String {
    if message.len() > MAX_ERROR_MESSAGE_LEN {
        let mut boundary = MAX_ERROR_MESSAGE_LEN;
        while boundary > 0 && !message.is_char_boundary(boundary) {
            boundary -= 1;
        }
        message.truncate(boundary);
        message.push_str("…[truncated]");
    }
    message
}

pub(crate) async fn provider_http_error(
    provider: &'static str,
    mut response: reqwest::Response,
) -> MailError {
    let status = response.status().as_u16();
    let retry_after = response
        .headers()
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok())
        .map(|seconds| Duration::from_secs(seconds.min(86_400)));
    // Provider errors can echo addresses, action URLs and arbitrary message
    // content. Consume only bounded chunks under the client deadline, then
    // retain status/retry metadata instead of trying to recognize every secret.
    if let Err(error) = bounded_error_body(provider, &mut response).await {
        return error;
    }
    MailError::from_provider_response(
        provider,
        status,
        "provider response body omitted [REDACTED]",
        retry_after,
    )
}

/// Reads the first 4 KiB of an error response, or the chunk that passes them.
/// Only fixed names may be looked for in it; it never reaches an error text.
pub(crate) async fn bounded_error_body(
    provider: &'static str,
    response: &mut reqwest::Response,
) -> Result<Vec<u8>, MailError> {
    let mut body = Vec::new();
    while body.len() < MAX_ERROR_MESSAGE_LEN {
        match response.chunk().await {
            Ok(Some(chunk)) => body.extend_from_slice(&chunk),
            Ok(None) => break,
            Err(_) => {
                return Err(MailError::transport(
                    provider,
                    "failed to read provider response",
                ));
            }
        }
    }
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    #[test]
    fn fail_closed_guard_outages_are_retryable_but_never_fail_over() {
        for error in [
            MailError::SuppressionUnavailable,
            MailError::AttachmentInspectionUnavailable,
            MailError::DeliveryInProgress {
                provider: "fixture",
            },
        ] {
            assert_eq!(error.failure_class(), MailFailureClass::Transient);
            assert!(!error.is_failover_eligible());
        }
        assert!(MailError::transport("fixture", "down").is_failover_eligible());
        for permanent in [
            MailError::SuppressedRecipient { reason: "manual" },
            MailError::AttachmentRejected {
                reason: "type_mismatch",
            },
        ] {
            assert_eq!(permanent.failure_class(), MailFailureClass::Permanent);
        }
    }

    #[tokio::test]
    async fn http_rate_limit_is_bounded_redacted_and_typed() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind HTTP fixture");
        let address = listener.local_addr().expect("fixture address");
        let fixture = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().expect("accept fixture request");
            let mut request = [0_u8; 1_024];
            let _ = socket.read(&mut request).expect("read fixture request");
            let body = "password=provider_secret";
            write!(
                socket,
                "HTTP/1.1 429 Too Many Requests\r\nRetry-After: 999999\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .expect("write fixture response");
        });
        let response = reqwest::get(format!("http://{address}/mail"))
            .await
            .expect("fixture response");
        let error = provider_http_error("fixture", response).await;

        assert_eq!(error.failure_class(), MailFailureClass::RateLimited);
        assert_eq!(error.retry_after(), Some(Duration::from_secs(86_400)));
        assert!(!error.to_string().contains("provider_secret"));
        assert!(error.to_string().contains("[REDACTED]"));
        fixture.join().expect("HTTP fixture");
    }

    #[tokio::test]
    async fn an_error_body_is_read_only_up_to_4096_bytes() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind HTTP fixture");
        let address = listener.local_addr().expect("fixture address");
        let fixture = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().expect("accept fixture request");
            let mut request = [0_u8; 1_024];
            let _ = socket.read(&mut request).expect("read fixture request");
            // 4,096 of the 8,192 announced bytes, then the connection closes,
            // so reading past 4,096 bytes fails.
            write!(
                socket,
                "HTTP/1.1 503 Service Unavailable\r\nContent-Length: 8192\r\nConnection: close\r\n\r\n{}",
                "e".repeat(4_096)
            )
            .expect("write fixture response");
        });
        let response = reqwest::get(format!("http://{address}/mail"))
            .await
            .expect("fixture response");
        let error = provider_http_error("fixture", response).await;
        fixture.join().expect("HTTP fixture");
        assert!(
            matches!(
                error,
                MailError::ProviderResponse {
                    provider: "fixture",
                    status: 503,
                    ..
                }
            ),
            "{error:?}"
        );
    }

    #[test]
    fn failure_labels_and_error_detail_bounds_are_exact() {
        assert_eq!(MailFailureClass::Permanent.as_str(), "permanent");
        assert_eq!(MailFailureClass::Transient.as_str(), "transient");
        assert_eq!(MailFailureClass::RateLimited.as_str(), "rate_limited");
        // Runs against a deadline, so a truncation scan that stops moving
        // fails instead of hanging the test binary.
        let (done, finished) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            assert_eq!(bounded_message("short".to_string()), "short");
            let exact = "a".repeat(4_096);
            assert_eq!(bounded_message(exact.clone()), exact);
            assert_eq!(
                bounded_message("a".repeat(4_097)),
                format!("{}…[truncated]", "a".repeat(4_096))
            );
            // Byte 4,096 falls inside the two-byte `é`, so the cut moves back one byte.
            assert_eq!(
                bounded_message(format!("{}é", "a".repeat(4_095))),
                format!("{}…[truncated]", "a".repeat(4_095))
            );
            let _ = done.send(());
        });
        finished
            .recv_timeout(Duration::from_secs(60))
            .expect("bounded messages finish with the expected text");
    }
}
