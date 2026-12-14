use crate::ai::{AiError, Message};
use std::sync::OnceLock;
use std::time::Duration;

pub(super) const DEFAULT_REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
pub(super) const MAX_RESPONSE_BYTES: usize = 2 * 1024 * 1024;

pub(super) fn http_client() -> Result<&'static reqwest::Client, AiError> {
    static CLIENT: OnceLock<Result<reqwest::Client, reqwest::Error>> = OnceLock::new();
    CLIENT
        .get_or_init(|| {
            reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .no_proxy()
                .connect_timeout(Duration::from_secs(5))
                .timeout(DEFAULT_REQUEST_TIMEOUT)
                .build()
        })
        .as_ref()
        .map_err(|_| AiError::ConfigError("cannot initialize provider HTTP client".into()))
}

pub(super) async fn read_json(
    mut response: reqwest::Response,
    provider: &'static str,
) -> Result<serde_json::Value, AiError> {
    let oversized = || {
        AiError::ApiError(format!(
            "{provider} response exceeds {MAX_RESPONSE_BYTES} bytes"
        ))
    };
    if response
        .content_length()
        .is_some_and(|length| length > MAX_RESPONSE_BYTES as u64)
    {
        return Err(oversized());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(AiError::request)? {
        if bytes.len().saturating_add(chunk.len()) > MAX_RESPONSE_BYTES {
            return Err(oversized());
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes)
        .map_err(|_| AiError::ApiError(format!("{provider} returned invalid JSON")))
}

/// Joins every system message in conversation order, separated by a blank
/// line, for transports that accept a single system instruction.
///
/// A system message placed after other turns is still sent, but it is hoisted
/// into that single instruction.
pub(super) fn joined_system_text(messages: &[Message]) -> Option<String> {
    let mut parts = messages
        .iter()
        .filter(|message| message.role == "system")
        .map(|message| message.content.as_str())
        .peekable();
    parts.peek()?;
    Some(parts.collect::<Vec<_>>().join("\n\n"))
}

pub(super) fn endpoint(base_url: &str, path: &str) -> String {
    format!(
        "{}/{}",
        base_url.trim_end_matches('/'),
        path.trim_start_matches('/')
    )
}

pub(super) async fn success_response(
    response: reqwest::Response,
    provider: &'static str,
) -> Result<reqwest::Response, AiError> {
    if response.status().is_success() {
        Ok(response)
    } else {
        Err(super::http_error::status_error(response, provider).await)
    }
}

pub(super) fn openai_chat_content(
    response: &serde_json::Value,
    provider: &'static str,
) -> Result<String, AiError> {
    response["choices"][0]["message"]["content"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| AiError::ApiError(format!("{provider} returned no message content")))
}

/// Rejects an OpenAI-style completion whose first choice stopped at the output
/// token limit (`finish_reason` `length`) or had content withheld by a content
/// filter (`content_filter`), so partial text is never returned as complete.
pub(super) fn reject_incomplete_choice(
    response: &serde_json::Value,
    provider: &'static str,
) -> Result<(), AiError> {
    let (finish_reason, cause) = match response["choices"][0]["finish_reason"].as_str() {
        Some(reason @ "length") => (reason, "the reply reached the output token limit"),
        Some(reason @ "content_filter") => (reason, "a content filter withheld part of the reply"),
        _ => return Ok(()),
    };
    Err(AiError::ApiError(format!(
        "{provider} reply is incomplete: {cause} (finish_reason {finish_reason})"
    )))
}

pub(super) fn embedding_values(
    values: Option<&Vec<serde_json::Value>>,
    provider: &'static str,
) -> Result<Vec<f32>, AiError> {
    let values = values
        .ok_or_else(|| AiError::ApiError(format!("{provider} returned no embedding values")))?;
    values
        .iter()
        .map(|value| {
            let number = value.as_f64().ok_or_else(|| {
                AiError::ApiError(format!("{provider} returned a non-numeric embedding value"))
            })?;
            let number = number as f32;
            if number.is_finite() {
                Ok(number)
            } else {
                Err(AiError::ApiError(format!(
                    "{provider} returned a non-finite embedding value"
                )))
            }
        })
        .collect()
}

pub(super) fn image_mime_type(image_bytes: &[u8]) -> Result<&'static str, AiError> {
    super::super::vision::image_mime_type(image_bytes).ok_or_else(|| {
        AiError::ConfigError("vision input must be JPEG, PNG, WebP, or GIF".to_string())
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn test_endpoint_formatting() {
        assert_eq!(
            endpoint("https://api.openai.com/", "/v1/chat"),
            "https://api.openai.com/v1/chat"
        );
        assert_eq!(
            endpoint("https://api.openai.com", "v1/chat"),
            "https://api.openai.com/v1/chat"
        );
        assert_eq!(
            endpoint("https://api.openai.com///", "///v1/chat"),
            "https://api.openai.com/v1/chat"
        );
    }

    #[test]
    fn test_openai_chat_content() {
        let json: serde_json::Value = serde_json::json!({
            "choices": [
                {
                    "message": {
                        "content": "Hello world"
                    }
                }
            ]
        });
        assert_eq!(openai_chat_content(&json, "OpenAI").unwrap(), "Hello world");

        let invalid_json: serde_json::Value = serde_json::json!({ "choices": [] });
        assert!(openai_chat_content(&invalid_json, "OpenAI").is_err());
    }

    #[test]
    fn test_embedding_values() {
        let json_values = vec![
            serde_json::json!(1.0),
            serde_json::json!(2.5),
            serde_json::json!(-0.5),
        ];
        let floats = embedding_values(Some(&json_values), "Provider").unwrap();
        assert_eq!(floats, vec![1.0, 2.5, -0.5]);

        assert!(embedding_values(None, "Provider").is_err());

        let invalid_json_values = vec![serde_json::json!("not-a-number")];
        assert!(embedding_values(Some(&invalid_json_values), "Provider").is_err());

        let overflowing_json_values = vec![serde_json::json!(1.0e308)];
        assert!(embedding_values(Some(&overflowing_json_values), "Provider").is_err());
    }

    #[test]
    fn test_image_mime_type() {
        assert_eq!(
            image_mime_type(&[0xff, 0xd8, 0xff, 0x00]).unwrap(),
            "image/jpeg"
        );
        assert_eq!(
            image_mime_type(b"\x89PNG\r\n\x1a\n\x00").unwrap(),
            "image/png"
        );
        assert_eq!(
            image_mime_type(b"RIFF\x04\x00\x00\x00WEBP").unwrap(),
            "image/webp"
        );
        assert_eq!(image_mime_type(b"GIF89a").unwrap(), "image/gif");
        assert!(image_mime_type(b"RIFF\x04\x00\x00\x00WAVE").is_err());
        assert!(image_mime_type(&[0x00, 0x01, 0x02]).is_err());
    }

    #[test]
    fn native_try_live_constructors_reject_mock_credentials() {
        use super::super::anthropic::AnthropicProvider;
        use super::super::gemini::GeminiProvider;
        use super::super::openai::OpenAiProvider;

        fn assert_live_only<T>(
            provider_name: &str,
            build: fn(&str) -> Result<T, AiError>,
            is_mock: fn(&T) -> bool,
            live_key: &str,
        ) {
            for rejected in ["", "   ", "mock_user_secret", " mock_padded "] {
                let err = match build(rejected) {
                    Ok(_) => panic!("expected mock credential {rejected:?} to fail"),
                    Err(err) => err,
                };
                assert!(
                    matches!(
                        &err,
                        AiError::ConfigError(msg)
                            if msg.contains(provider_name)
                                && !msg.contains("mock_user_secret")
                                && !msg.contains("mock_padded")
                    ),
                    "unexpected error for {rejected:?}: {err:?}"
                );
            }
            let live = build(live_key).expect("live key should succeed");
            assert!(!is_mock(&live));
        }

        assert_live_only(
            "OpenAI",
            |k| OpenAiProvider::try_live(k),
            |p| p.mode.is_mock(),
            "sk-live-example",
        );
        assert_live_only(
            "Gemini",
            |k| GeminiProvider::try_live(k),
            |p| p.mode.is_mock(),
            "AIzaSyLiveExample",
        );
        assert_live_only(
            "Anthropic",
            |k| AnthropicProvider::try_live(k),
            |p| p.mode.is_mock(),
            "sk-ant-live",
        );
    }
}
