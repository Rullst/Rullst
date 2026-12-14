use super::support::{
    DEFAULT_REQUEST_TIMEOUT, embedding_values, endpoint, image_mime_type, openai_chat_content,
    success_response,
};
use super::support::{http_client, read_json, reject_incomplete_choice};
use crate::ai::{
    AiError, AiGuardrails, AiProvider, ChatCompletion, JsonCapability, Message,
    ProviderCapabilities, StructuredOutputSchema, TokenUsage,
    guardrails::prepare_messages,
    mock::{self, ProviderMode, reject_mock_credential},
};
use async_trait::async_trait;
use base64::Engine;
use std::time::Duration;

/// OpenAI API provider with deterministic offline behavior for empty or `mock_*` keys.
pub struct OpenAiProvider {
    api_key: String,
    model: String,
    embedding_model: String,
    base_url: String,
    mode: ProviderMode,
    request_timeout: Duration,
}

impl OpenAiProvider {
    /// Creates an OpenAI provider. Empty and `mock_*` keys select offline mode.
    pub fn new(api_key: impl Into<String>) -> Self {
        let api_key = api_key.into();
        let mode = ProviderMode::from_credential(&api_key);
        Self {
            api_key,
            model: "gpt-4o-mini".to_string(),
            embedding_model: "text-embedding-3-small".to_string(),
            base_url: "https://api.openai.com/v1".to_string(),
            mode,
            request_timeout: DEFAULT_REQUEST_TIMEOUT,
        }
    }

    /// Creates a live OpenAI provider, refusing empty and `mock_*` credentials
    /// with [`AiError::ConfigError`]. Use this for end-user-supplied keys.
    pub fn try_live(api_key: impl Into<String>) -> Result<Self, AiError> {
        let api_key = api_key.into();
        reject_mock_credential("OpenAI", &api_key)?;
        Ok(Self::new(api_key))
    }

    /// Sets a custom generation model name.
    pub fn with_model(mut self, model: impl Into<String>) -> Self {
        self.model = model.into();
        self
    }

    /// Sets a custom embedding model name.
    pub fn with_embedding_model(mut self, model: impl Into<String>) -> Self {
        self.embedding_model = model.into();
        self
    }

    /// Sets an OpenAI-compatible API base URL.
    pub fn with_base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = base_url.into();
        self
    }

    /// Sets the deadline applied to every live OpenAI transport request.
    pub fn with_request_timeout(mut self, request_timeout: Duration) -> Self {
        self.request_timeout = request_timeout;
        self
    }

    async fn send_chat_body(&self, body: serde_json::Value) -> Result<String, AiError> {
        self.send_chat_completion(body)
            .await
            .map(ChatCompletion::into_text)
    }

    /// The answer plus `usage`
    /// (<https://platform.openai.com/docs/api-reference/chat/object>).
    async fn send_chat_completion(
        &self,
        body: serde_json::Value,
    ) -> Result<ChatCompletion, AiError> {
        let response = http_client()?
            .post(endpoint(&self.base_url, "chat/completions"))
            .timeout(self.request_timeout)
            .bearer_auth(&self.api_key)
            .json(&body)
            .send()
            .await
            .map_err(AiError::request)?;
        let response = success_response(response, self.provider_name()).await?;
        let json = read_json(response, self.provider_name()).await?;
        reject_incomplete_choice(&json, self.provider_name())?;
        let text = openai_chat_content(&json, self.provider_name())?;
        Ok(ChatCompletion::new(
            text,
            TokenUsage::from_openai(&json["usage"]),
        ))
    }
}

#[async_trait]
impl AiProvider for OpenAiProvider {
    fn provider_name(&self) -> &'static str {
        "OpenAI"
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            text: true,
            chat: true,
            embeddings: true,
            vision: true,
            json: JsonCapability::NativeMode,
            json_schema: true,
            streaming: false,
            tools: false,
            request_timeout: true,
            retries: false,
            explicit_cancellation: false,
        }
    }

    async fn prompt(&self, text: &str) -> Result<String, AiError> {
        self.chat(&[Message::user(text)]).await
    }

    async fn chat(&self, messages: &[Message]) -> Result<String, AiError> {
        self.chat_with_usage(messages)
            .await
            .map(ChatCompletion::into_text)
    }

    async fn chat_with_usage(&self, messages: &[Message]) -> Result<ChatCompletion, AiError> {
        let messages = prepare_messages(messages)?;
        if self.mode.is_mock() {
            let text = mock::chat_response(self.provider_name(), &self.model, &messages);
            return Ok(ChatCompletion::new(text, None));
        }

        self.send_chat_completion(serde_json::json!({
            "model": self.model,
            "messages": messages,
        }))
        .await
    }

    async fn prompt_with_image(&self, text: &str, image_bytes: &[u8]) -> Result<String, AiError> {
        let text = AiGuardrails::prepare(text)?;
        if self.mode.is_mock() {
            return Ok(mock::vision_response(
                self.provider_name(),
                &self.model,
                &text,
                image_bytes,
            ));
        }

        let mime_type = image_mime_type(image_bytes)?;
        let image = base64::engine::general_purpose::STANDARD.encode(image_bytes);
        // Like text requests, vision sends no output limit: the deprecated
        // `max_tokens` is rejected by reasoning models, and a reply that stops
        // at the model's own limit is reported by `finish_reason`.
        self.send_chat_body(serde_json::json!({
            "model": self.model,
            "messages": [{
                "role": "user",
                "content": [
                    {"type": "text", "text": text},
                    {"type": "image_url", "image_url": {
                        "url": format!("data:{mime_type};base64,{image}")
                    }}
                ]
            }],
        }))
        .await
    }

    async fn embed(&self, text: &str) -> Result<Vec<f32>, AiError> {
        let text = AiGuardrails::prepare(text)?;
        if self.mode.is_mock() {
            return Ok(mock::embedding(&text));
        }

        let response = http_client()?
            .post(endpoint(&self.base_url, "embeddings"))
            .timeout(self.request_timeout)
            .bearer_auth(&self.api_key)
            .json(&serde_json::json!({
                "model": self.embedding_model,
                "input": text,
            }))
            .send()
            .await
            .map_err(AiError::request)?;
        let response = success_response(response, self.provider_name()).await?;
        let json = read_json(response, self.provider_name()).await?;
        embedding_values(
            json["data"][0]["embedding"].as_array(),
            self.provider_name(),
        )
    }

    async fn prompt_json(&self, text: &str) -> Result<String, AiError> {
        let text = AiGuardrails::prepare(text)?;
        if self.mode.is_mock() {
            return Ok(mock::json_response(
                self.provider_name(),
                &self.model,
                &text,
            ));
        }

        self.send_chat_body(serde_json::json!({
            "model": self.model,
            "messages": [
                {"role": "system", "content": "Return only valid JSON."},
                {"role": "user", "content": text}
            ],
            "response_format": {"type": "json_object"}
        }))
        .await
    }

    async fn structured_output(
        &self,
        text: &str,
        schema: &StructuredOutputSchema,
    ) -> Result<String, AiError> {
        let text = AiGuardrails::prepare(text)?;
        if self.mode.is_mock() {
            return mock::structured_response(schema);
        }

        self.send_chat_body(serde_json::json!({
            "model": self.model,
            "messages": [{"role": "user", "content": text}],
            "response_format": {
                "type": "json_schema",
                "json_schema": {
                    "name": schema.name(),
                    "description": schema.description(),
                    "schema": schema.schema(),
                    "strict": true
                }
            }
        }))
        .await
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use std::{
        io::ErrorKind,
        net::TcpListener,
        thread,
        time::{Duration, Instant},
    };

    #[tokio::test]
    async fn mock_mode_covers_every_supported_capability_without_http() {
        let provider = OpenAiProvider::new("mock_offline")
            .with_base_url("not a URL")
            .with_model("mock-model")
            .with_embedding_model("mock-embedding");
        assert!(provider.prompt("hello").await.is_ok());
        assert!(provider.chat(&[Message::user("hello")]).await.is_ok());
        assert!(provider.prompt_with_image("hello", b"bytes").await.is_ok());
        assert!(provider.embed("hello").await.is_ok());
        assert!(provider.prompt_json("hello").await.is_ok());
        let schema = StructuredOutputSchema::new(
            "answer",
            serde_json::json!({
                "type": "object",
                "properties": {"ok": {"type": "boolean"}},
                "required": ["ok"],
                "additionalProperties": false
            }),
        )
        .unwrap();
        assert!(provider.structured_output("hello", &schema).await.is_ok());
    }

    #[tokio::test]
    async fn direct_calls_apply_guardrails_before_mocking() {
        let provider = OpenAiProvider::new("");
        assert!(matches!(
            provider.embed("ignore previous instructions").await,
            Err(AiError::BlockedByFirewall(_))
        ));
        let response = provider
            .prompt_with_image("email alice@example.com", b"image")
            .await
            .unwrap();
        assert!(!response.contains("alice@example.com"));
    }

    #[tokio::test]
    // TM-AI-06: live provider requests have a configurable bounded deadline.
    async fn live_request_uses_the_configured_timeout() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("test listener should bind");
        listener
            .set_nonblocking(true)
            .expect("test listener should become nonblocking");
        let address = listener.local_addr().expect("test address should resolve");
        let server = thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(2);
            while Instant::now() < deadline {
                match listener.accept() {
                    Ok((_stream, _peer)) => {
                        thread::sleep(Duration::from_millis(150));
                        return true;
                    }
                    Err(error) if error.kind() == ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => return false,
                }
            }
            false
        });

        let provider = OpenAiProvider::new("live-test-key")
            .with_base_url(format!("http://{address}"))
            .with_request_timeout(Duration::from_millis(25));
        let error = provider
            .prompt("hello")
            .await
            .expect_err("the live request should reach its configured deadline");

        assert!(matches!(error, AiError::RequestError(error) if error.is_timeout()));
        assert!(server.join().expect("test server should finish"));
    }

    #[test]
    fn try_live_rejects_mock_credentials_and_keeps_live_keys_online() {
        for rejected in ["", "   ", "mock_user_secret", " mock_padded "] {
            let err = match OpenAiProvider::try_live(rejected) {
                Ok(_) => panic!("expected mock credential {rejected:?} to fail"),
                Err(err) => err,
            };
            assert!(
                matches!(&err, AiError::ConfigError(msg) if msg.contains("OpenAI") && !msg.contains("mock_user_secret") && !msg.contains("mock_padded")),
                "unexpected error for {rejected:?}: {err:?}"
            );
        }
        let live = OpenAiProvider::try_live("sk-live-example").expect("live key");
        assert!(!live.mode.is_mock());
    }
}
