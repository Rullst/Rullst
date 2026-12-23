use thiserror::Error;

/// Official errors of the Rullst Connect library
#[derive(Error, Debug)]
#[non_exhaustive]
pub enum ConnectError {
    #[error("Invalid provider configuration for '{field}': {reason}")]
    InvalidConfiguration { field: &'static str, reason: String },

    #[error("Offline provider fallback rejected the operation: {0}")]
    Offline(String),

    #[error("JWK with key ID '{0}' was not found after refreshing the provider key set")]
    JwkNotFound(String),

    #[error("HTTP request failed: {0}")]
    Reqwest(String),

    #[error("Failed to parse JSON: {0}")]
    Json(String),

    #[error("Failed to decode Base64: {0}")]
    Base64(String),

    #[error("JWT processing failed: {0}")]
    Jwt(String),

    #[error("System time error: {0}")]
    Time(String),

    #[error("Missing token or unexpected response: {0}")]
    Token(String),

    /// The provider rejected the request. `code` is its OAuth `error` value
    /// (for example `invalid_grant` or `authorization_pending`) or
    /// `HTTP_<status>`, whether the error arrived with an error status or, as
    /// GitHub does, inside a successful response.
    #[error("Provider API Error ({code}): {message}")]
    ProviderApiError { code: String, message: String },

    #[error("Provider specific error: {0}")]
    Provider(String),

    #[error("Invalid CSRF state: {0}")]
    InvalidState(String),

    #[error("Server-side OAuth session error: {0}")]
    Session(String),

    /// A refresh grant succeeded, but a later step (profile lookup, ID-token
    /// validation or the response's lifetime) failed.
    ///
    /// Providers that rotate refresh tokens have already consumed the one
    /// that was sent, so the newly issued tokens are carried here instead of
    /// being dropped. `AutoRefreshingSession` keeps the rotated refresh token
    /// and returns `source`. Added in v13.
    #[error("the provider refreshed the tokens, but a follow-up step failed: {source}")]
    RefreshIncomplete {
        /// Tokens the provider issued before the failure.
        tokens: Box<IssuedTokens>,
        /// The failure that followed the successful refresh grant.
        source: Box<ConnectError>,
    },
}

/// Tokens a provider issued before a later refresh step failed.
///
/// `Debug` redacts both tokens. Persist them only in an encrypted secret store
/// bound to the owning account and provider. Added in v13.
#[derive(Clone)]
#[non_exhaustive]
pub struct IssuedTokens {
    access_token: secrecy::SecretString,
    refresh_token: Option<secrecy::SecretString>,
    expires_in: Option<u64>,
}

impl IssuedTokens {
    pub(crate) fn new(
        access_token: String,
        refresh_token: Option<String>,
        expires_in: Option<u64>,
    ) -> Self {
        Self {
            access_token: access_token.into(),
            refresh_token: refresh_token.map(Into::into),
            expires_in,
        }
    }

    /// Returns the newly issued access token.
    pub fn access_token(&self) -> &secrecy::SecretString {
        &self.access_token
    }

    /// Returns the rotated refresh token, when the provider issued one.
    pub fn refresh_token(&self) -> Option<&secrecy::SecretString> {
        self.refresh_token.as_ref()
    }

    /// Returns the validated lifetime in seconds, when one was usable.
    pub fn expires_in(&self) -> Option<u64> {
        self.expires_in
    }
}

impl std::fmt::Debug for IssuedTokens {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("IssuedTokens")
            .field("access_token", &"[REDACTED]")
            .field(
                "refresh_token",
                &self.refresh_token.as_ref().map(|_| "[REDACTED]"),
            )
            .field("expires_in", &self.expires_in)
            .finish()
    }
}

/// Wraps `source` with the tokens in a refresh response that carried an
/// access token; otherwise nothing was issued and `source` is returned.
pub(crate) fn refresh_incomplete(
    response: &serde_json::Value,
    source: ConnectError,
) -> ConnectError {
    if response["error"].is_string() {
        return source;
    }
    let Some(access_token) = response["access_token"].as_str() else {
        return source;
    };
    let tokens = IssuedTokens::new(
        access_token.to_owned(),
        response["refresh_token"].as_str().map(String::from),
        crate::provider::token_lifetime(response).ok().flatten(),
    );
    ConnectError::RefreshIncomplete {
        tokens: Box::new(tokens),
        source: Box::new(source),
    }
}

/// Maximum bytes of a provider-supplied error description kept in an error.
pub(crate) const MAX_PROVIDER_ERROR_MESSAGE_BYTES: usize = 512;
/// Maximum bytes of a provider-supplied OAuth error code kept in an error.
pub(crate) const MAX_PROVIDER_ERROR_CODE_BYTES: usize = 128;
const TRUNCATION_MARKER: &str = "... (truncated)";

/// Copies at most `max_bytes` of provider-controlled text, cutting at the last
/// UTF-8 character boundary at or below the limit and marking the truncation.
///
/// Provider bodies are untrusted and may be localized, so a byte limit must
/// never split a multi-byte character.
pub(crate) fn bounded_provider_text(text: &str, max_bytes: usize) -> String {
    if text.len() <= max_bytes {
        return text.to_owned();
    }
    let end = (0..=max_bytes)
        .rev()
        .find(|&index| text.is_char_boundary(index))
        .unwrap_or(0);
    let mut bounded = String::with_capacity(end.saturating_add(TRUNCATION_MARKER.len()));
    bounded.push_str(text.get(..end).unwrap_or_default());
    bounded.push_str(TRUNCATION_MARKER);
    bounded
}

/// Most field names of an unrecognized body that its description lists.
const MAX_DESCRIBED_FIELDS: usize = 8;
/// Longest field name a description repeats.
const MAX_DESCRIBED_FIELD_BYTES: usize = 40;

/// Describes a response body without any of its values: a body in no
/// recognized error format can hold tokens, codes or secrets.
///
/// Names are the provider's too, so only plain words (ASCII letters, `_`,
/// `-` and `.`) are repeated; the other fields are counted.
pub(crate) fn describe_body(body: &serde_json::Value) -> String {
    use serde_json::Value;
    let fields = match body {
        Value::Null => return "Unknown error".to_owned(),
        Value::String(text) => {
            return format!("unrecognized response body: {} bytes of text", text.len());
        }
        Value::Object(fields) => fields,
        Value::Array(_) => return "unrecognized response body: a JSON array".to_owned(),
        Value::Bool(_) | Value::Number(_) => {
            return "unrecognized response body: a JSON value".to_owned();
        }
    };
    let names = fields
        .keys()
        .filter(|name| {
            (1..=MAX_DESCRIBED_FIELD_BYTES).contains(&name.len())
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphabetic() || matches!(byte, b'_' | b'-' | b'.'))
        })
        .take(MAX_DESCRIBED_FIELDS)
        .map(String::as_str)
        .collect::<Vec<_>>();
    // An OAuth `error` alone is a complete answer: its code is in `code`.
    let described = if fields.get("error").is_some_and(Value::is_string) {
        "no error description; the response is a JSON object"
    } else {
        "unrecognized response body: JSON object"
    };
    let mut description = described.to_owned();
    if !names.is_empty() {
        description.push_str(" with ");
        description.push_str(&names.join(", "));
    }
    let others = fields.len().saturating_sub(names.len());
    if others > 0 {
        description.push_str(&format!(" and {others} other field(s)"));
    }
    description
}

/// The error for a body without the expected fields or types. Serde repeats
/// the offending value (a whole form-encoded body, for example), so only the
/// name of a missing field and the expected type are kept.
pub(crate) fn unexpected_body(error: serde_json::Error) -> ConnectError {
    let text = error.to_string();
    let expected = text
        .starts_with("invalid ")
        .then(|| text.rsplit_once(", expected "))
        .flatten();
    ConnectError::Json(match expected {
        _ if text.starts_with("missing field `") => text,
        Some((_, expected)) => format!("unexpected value, expected {expected}"),
        None => "unexpected response body".to_owned(),
    })
}

/// Builds the error for an OAuth `error` object returned with a success status.
///
/// It carries the same structured, bounded `code` and `message` as an error
/// status, so callers can match OAuth codes without parsing display text.
pub(crate) fn provider_returned_error(error: &str, description: &str) -> ConnectError {
    let message = if description.is_empty() {
        "Unknown error"
    } else {
        description
    };
    ConnectError::ProviderApiError {
        code: bounded_provider_text(error, MAX_PROVIDER_ERROR_CODE_BYTES),
        message: bounded_provider_text(message, MAX_PROVIDER_ERROR_MESSAGE_BYTES),
    }
}

// No public `From` conversion names a dependency's error type, so `reqwest`,
// `serde_json`, `base64` and `jsonwebtoken` stay out of the public API; the
// crate converts them with these constructors, keeping the same variants and
// messages.
impl ConnectError {
    pub(crate) fn http(err: reqwest::Error) -> Self {
        Self::Reqwest(err.to_string())
    }

    // The local identity provider encodes its tokens with it; bodies of
    // responses go through `unexpected_body`, which repeats no value.
    #[cfg(any(feature = "axum", test))]
    pub(crate) fn json(err: serde_json::Error) -> Self {
        Self::Json(err.to_string())
    }

    pub(crate) fn jwt(err: jsonwebtoken::errors::Error) -> Self {
        Self::Jwt(err.to_string())
    }
}

impl From<std::time::SystemTimeError> for ConnectError {
    fn from(err: std::time::SystemTimeError) -> Self {
        ConnectError::Time(err.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg_attr(miri, ignore)]
    fn dependency_errors_keep_their_variants_and_messages() {
        let err = reqwest::Client::new()
            .get("htt p://invalid")
            .build()
            .unwrap_err();
        let message = err.to_string();
        let connect_err = ConnectError::http(err);
        assert!(matches!(&connect_err, ConnectError::Reqwest(text) if *text == message));
        assert_eq!(
            connect_err.to_string(),
            format!("HTTP request failed: {message}")
        );

        let err = serde_json::from_str::<serde_json::Value>("invalid json").unwrap_err();
        let message = err.to_string();
        let connect_err = ConnectError::json(err);
        assert!(matches!(&connect_err, ConnectError::Json(text) if *text == message));
        assert_eq!(
            connect_err.to_string(),
            format!("Failed to parse JSON: {message}")
        );

        let err = jsonwebtoken::decode_header("invalid.jwt.header").unwrap_err();
        let message = err.to_string();
        let connect_err = ConnectError::jwt(err);
        assert!(matches!(&connect_err, ConnectError::Jwt(text) if *text == message));
        assert_eq!(
            connect_err.to_string(),
            format!("JWT processing failed: {message}")
        );
    }

    #[test]
    fn test_time_error_conversion() {
        let err = std::time::SystemTime::UNIX_EPOCH
            .duration_since(std::time::SystemTime::now())
            .unwrap_err();
        let connect_err: ConnectError = err.into();
        match connect_err {
            ConnectError::Time(_) => (),
            _ => panic!("Expected ConnectError::Time"),
        }
    }

    #[test]
    fn test_error_debug_and_display() {
        let errors = vec![
            ConnectError::InvalidConfiguration {
                field: "redirect_url",
                reason: "test".to_string(),
            },
            ConnectError::Offline("test".to_string()),
            ConnectError::JwkNotFound("test".to_string()),
            ConnectError::Reqwest("test".to_string()),
            ConnectError::Json("test".to_string()),
            ConnectError::Base64("test".to_string()),
            ConnectError::Jwt("test".to_string()),
            ConnectError::Time("test".to_string()),
            ConnectError::Token("test".to_string()),
            ConnectError::ProviderApiError {
                code: "400".to_string(),
                message: "test".to_string(),
            },
            ConnectError::Provider("test".to_string()),
            ConnectError::InvalidState("test".to_string()),
            ConnectError::Session("test".to_string()),
            ConnectError::RefreshIncomplete {
                tokens: Box::new(IssuedTokens::new(
                    "issued-access".to_string(),
                    Some("issued-refresh".to_string()),
                    Some(60),
                )),
                source: Box::new(ConnectError::Provider("test".to_string())),
            },
        ];

        for err in errors {
            let debug = format!("{:?}", err);
            let display = format!("{}", err);
            assert!(!debug.contains("issued-") && !display.contains("issued-"));
        }
    }

    #[test]
    fn issued_tokens_debug_names_which_tokens_were_issued() {
        let both = IssuedTokens::new("access".to_string(), Some("refresh".to_string()), Some(60));
        assert_eq!(
            format!("{both:?}"),
            "IssuedTokens { access_token: \"[REDACTED]\", refresh_token: Some(\"[REDACTED]\"), \
             expires_in: Some(60) }"
        );
        let access_only = IssuedTokens::new("access".to_string(), None, None);
        assert_eq!(
            format!("{access_only:?}"),
            "IssuedTokens { access_token: \"[REDACTED]\", refresh_token: None, expires_in: None }"
        );
    }
}
