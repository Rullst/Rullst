//! Capability-declared transport for OpenAI-compatible local and cloud APIs,
//! with presets for DeepSeek and Ollama.

use super::support::{DEFAULT_REQUEST_TIMEOUT, embedding_values, endpoint, image_mime_type};
use crate::ai::{
    AiError, AiGuardrails, AiProvider, ChatCompletion, Message, ProviderCapabilities,
    StructuredOutputSchema, TokenUsage,
    guardrails::prepare_messages,
    mock::{self, ProviderMode, reject_mock_credential},
};
use async_trait::async_trait;
use base64::Engine;
use futures_util::StreamExt;
use std::{fmt, time::Duration};
use zeroize::Zeroizing;

mod capabilities;
mod config;
mod deepseek;
mod ollama;
mod stream;
pub use capabilities::OpenAiCompatibleCapabilities;
use config::{EndpointScope, validate_api_key, validate_base_url, validate_model};

const MAX_IMAGE_BYTES: usize = 10 * 1_024 * 1_024;
const MAX_RESPONSE_BYTES: usize = 2 * 1_024 * 1_024;
/// Where offline providers point; mock mode never sends a request.
const OFFLINE_BASE_URL: &str = "https://offline.invalid/v1";

/// The service a preset constructor configured. It names the provider and
/// selects the few requests that service shapes differently.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Preset {
    Generic,
    DeepSeek,
    Ollama,
}

enum CompatibleAuthentication {
    None,
    Bearer(Zeroizing<String>),
}

/// Explicit adapter for servers implementing the bounded OpenAI-compatible
/// request/response shapes documented by Rullst.
///
/// [`Self::deepseek`] and [`Self::ollama`] configure it for DeepSeek's API
/// and for an Ollama server. It is not an arbitrary-HTTP adapter. APIs with
/// different authentication, paths, streaming, message, tool, or response
/// semantics should implement [`AiProvider`] directly.
pub struct OpenAiCompatibleProvider {
    preset: Preset,
    base_url: String,
    model: String,
    embedding_model: String,
    authentication: CompatibleAuthentication,
    mode: ProviderMode,
    capabilities: OpenAiCompatibleCapabilities,
    client: reqwest::Client,
    request_timeout: Duration,
}

impl OpenAiCompatibleProvider {
    /// Creates a live unauthenticated provider for an exact loopback endpoint.
    ///
    /// Plain HTTP is accepted only for a literal loopback IP. Rullst
    /// never probes or starts a local model server implicitly.
    pub fn try_local(
        base_url: impl Into<String>,
        model: impl Into<String>,
    ) -> Result<Self, AiError> {
        Self::try_build(
            base_url.into(),
            model.into(),
            CompatibleAuthentication::None,
            ProviderMode::Live,
            EndpointScope::Loopback,
        )
    }

    /// Creates a Bearer-authenticated provider for an exact loopback endpoint.
    ///
    /// Empty and `mock_*` keys select deterministic offline mode. Use
    /// [`Self::try_local`] when the local server requires no credential.
    pub fn try_local_with_bearer(
        base_url: impl Into<String>,
        api_key: impl Into<String>,
        model: impl Into<String>,
    ) -> Result<Self, AiError> {
        let api_key = api_key.into();
        validate_api_key(&api_key)?;
        let mode = ProviderMode::from_credential(&api_key);
        Self::try_build(
            base_url.into(),
            model.into(),
            CompatibleAuthentication::Bearer(Zeroizing::new(api_key)),
            mode,
            EndpointScope::Loopback,
        )
    }

    /// Creates a live Bearer-authenticated provider for an exact loopback
    /// endpoint, refusing empty and `mock_*` credentials with
    /// [`AiError::ConfigError`].
    pub fn try_local_with_bearer_live(
        base_url: impl Into<String>,
        api_key: impl Into<String>,
        model: impl Into<String>,
    ) -> Result<Self, AiError> {
        let api_key = api_key.into();
        reject_mock_credential("OpenAI-compatible", &api_key)?;
        Self::try_local_with_bearer(base_url, api_key, model)
    }

    /// Creates a cloud provider using HTTPS and Bearer authentication.
    ///
    /// Empty and `mock_*` API keys select deterministic offline mode without
    /// contacting the configured endpoint.
    pub fn try_cloud(
        base_url: impl Into<String>,
        api_key: impl Into<String>,
        model: impl Into<String>,
    ) -> Result<Self, AiError> {
        let api_key = api_key.into();
        validate_api_key(&api_key)?;
        let mode = ProviderMode::from_credential(&api_key);
        Self::try_build(
            base_url.into(),
            model.into(),
            CompatibleAuthentication::Bearer(Zeroizing::new(api_key)),
            mode,
            EndpointScope::Cloud,
        )
    }

    /// Creates a live cloud provider using HTTPS and Bearer authentication,
    /// refusing empty and `mock_*` credentials with [`AiError::ConfigError`].
    pub fn try_cloud_live(
        base_url: impl Into<String>,
        api_key: impl Into<String>,
        model: impl Into<String>,
    ) -> Result<Self, AiError> {
        let api_key = api_key.into();
        reject_mock_credential("OpenAI-compatible", &api_key)?;
        Self::try_cloud(base_url, api_key, model)
    }

    /// Creates an explicit deterministic offline fixture.
    pub fn mock(model: impl Into<String>) -> Result<Self, AiError> {
        Self::try_build(
            OFFLINE_BASE_URL.to_string(),
            model.into(),
            CompatibleAuthentication::Bearer(Zeroizing::new("mock_compatible".to_string())),
            ProviderMode::Mock,
            EndpointScope::Cloud,
        )
    }

    /// Declares the optional request shapes supported by this exact endpoint
    /// and model configuration.
    #[must_use]
    pub fn with_capabilities(mut self, capabilities: OpenAiCompatibleCapabilities) -> Self {
        self.capabilities = capabilities;
        self
    }

    /// Selects the generation model, for example `deepseek-v4-pro` on the
    /// [`Self::deepseek`] preset. The embedding model is unchanged.
    pub fn try_with_model(mut self, model: impl Into<String>) -> Result<Self, AiError> {
        let model = model.into();
        validate_model("generation model", &model)?;
        self.model = model;
        Ok(self)
    }

    /// Selects the model sent to the `/embeddings` endpoint.
    pub fn try_with_embedding_model(mut self, model: impl Into<String>) -> Result<Self, AiError> {
        let model = model.into();
        validate_model("embedding model", &model)?;
        self.embedding_model = model;
        Ok(self)
    }

    /// Points a preset at a local fixture server, skipping the scope check.
    #[cfg(test)]
    pub(in crate::ai::providers) fn with_test_base_url(mut self, base_url: &str) -> Self {
        base_url
            .trim_end_matches('/')
            .clone_into(&mut self.base_url);
        self
    }

    /// Sets the deadline applied to every live transport request.
    #[must_use]
    pub fn with_request_timeout(mut self, request_timeout: Duration) -> Self {
        self.request_timeout = request_timeout;
        self
    }

    fn try_build(
        base_url: String,
        model: String,
        authentication: CompatibleAuthentication,
        mode: ProviderMode,
        scope: EndpointScope,
    ) -> Result<Self, AiError> {
        validate_model("generation model", &model)?;
        let base_url = validate_base_url(base_url, scope)?;
        // The pooled client every built-in adapter shares: no redirects, no
        // ambient proxy and a five-second connect deadline. `request` sets
        // this provider's whole-request deadline on each request.
        let client = super::support::http_client()?.clone();
        Ok(Self {
            preset: Preset::Generic,
            base_url,
            embedding_model: model.clone(),
            model,
            authentication,
            mode,
            capabilities: OpenAiCompatibleCapabilities::chat_only(),
            client,
            request_timeout: DEFAULT_REQUEST_TIMEOUT,
        })
    }

    fn request(&self, path: &str) -> reqwest::RequestBuilder {
        let request = self
            .client
            .post(endpoint(&self.base_url, path))
            .timeout(self.request_timeout);
        match &self.authentication {
            CompatibleAuthentication::None => request,
            CompatibleAuthentication::Bearer(api_key) => request.bearer_auth(api_key.as_str()),
        }
    }

    async fn request_json(
        &self,
        path: &str,
        body: serde_json::Value,
    ) -> Result<serde_json::Value, AiError> {
        let response = self
            .request(path)
            .json(&body)
            .send()
            .await
            .map_err(redacted_transport_error)?;
        if !response.status().is_success() {
            return Err(super::http_error::status_error(response, self.provider_name()).await);
        }
        if response
            .content_length()
            .is_some_and(|length| length > MAX_RESPONSE_BYTES as u64)
        {
            return Err(response_size_error());
        }

        let mut bytes = Vec::new();
        let mut stream = response.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(redacted_transport_error)?;
            if bytes.len().saturating_add(chunk.len()) > MAX_RESPONSE_BYTES {
                return Err(response_size_error());
            }
            bytes.extend_from_slice(&chunk);
        }
        serde_json::from_slice(&bytes).map_err(AiError::json)
    }

    async fn send_chat_body(&self, body: serde_json::Value) -> Result<String, AiError> {
        self.send_chat_completion(body)
            .await
            .map(ChatCompletion::into_text)
    }

    /// The answer plus the `usage` object a compatible server may send. A
    /// reply cut at the output token limit or withheld by a content filter is
    /// an error, as on the streaming path.
    async fn send_chat_completion(
        &self,
        body: serde_json::Value,
    ) -> Result<ChatCompletion, AiError> {
        let json = self.request_json("chat/completions", body).await?;
        super::support::reject_incomplete_choice(&json, self.provider_name())?;
        let text = super::support::openai_chat_content(&json, self.provider_name())?;
        Ok(ChatCompletion::new(
            text,
            TokenUsage::from_openai(&json["usage"]),
        ))
    }

    fn unsupported(&self, capability: &'static str) -> AiError {
        AiError::UnsupportedCapability {
            provider: self.provider_name(),
            capability,
        }
    }

    /// Whether structured output is declared and, on DeepSeek, available for
    /// the configured model.
    fn json_schema_supported(&self) -> bool {
        self.capabilities.json_schema
            && (self.preset != Preset::DeepSeek || deepseek::schema_model(&self.model))
    }
}

impl fmt::Debug for OpenAiCompatibleProvider {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("OpenAiCompatibleProvider")
            .field("preset", &self.preset)
            .field("base_url", &"[CONFIGURED]")
            .field("model", &self.model)
            .field("embedding_model", &self.embedding_model)
            .field("authentication", &"[REDACTED]")
            .field("mode", &self.mode)
            .field("capabilities", &self.capabilities)
            .field("request_timeout", &self.request_timeout)
            .finish_non_exhaustive()
    }
}

#[async_trait]
impl AiProvider for OpenAiCompatibleProvider {
    fn provider_name(&self) -> &'static str {
        match self.preset {
            Preset::Generic => "OpenAI-compatible",
            Preset::DeepSeek => "DeepSeek",
            Preset::Ollama => "Ollama",
        }
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            json_schema: self.json_schema_supported(),
            ..self.capabilities.provider_capabilities()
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
            "stream": false,
        }))
        .await
    }

    async fn embed(&self, text: &str) -> Result<Vec<f32>, AiError> {
        let text = AiGuardrails::prepare(text)?;
        if !self.capabilities.embeddings {
            return Err(self.unsupported("text embeddings"));
        }
        if self.mode.is_mock() {
            return Ok(mock::embedding(&text));
        }
        let json = self
            .request_json(
                "embeddings",
                serde_json::json!({
                    "model": self.embedding_model,
                    "input": text,
                }),
            )
            .await?;
        embedding_values(
            json["data"][0]["embedding"].as_array(),
            self.provider_name(),
        )
    }

    async fn prompt_with_image(&self, text: &str, image_bytes: &[u8]) -> Result<String, AiError> {
        let text = AiGuardrails::prepare(text)?;
        if !self.capabilities.vision {
            return Err(self.unsupported("vision input"));
        }
        if image_bytes.len() > MAX_IMAGE_BYTES {
            return Err(AiError::ConfigError(
                "OpenAI-compatible vision input exceeds 10 MiB".to_string(),
            ));
        }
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
            "stream": false,
        }))
        .await
    }

    async fn prompt_json(&self, text: &str) -> Result<String, AiError> {
        let text = AiGuardrails::prepare(text)?;
        if !self.capabilities.json_mode {
            return Err(self.unsupported("native JSON response mode"));
        }
        if self.mode.is_mock() {
            return Ok(mock::json_response(
                self.provider_name(),
                &self.model,
                &text,
            ));
        }
        // DeepSeek's JSON mode requires the word "json" in the prompt.
        let messages = if self.preset == Preset::DeepSeek {
            serde_json::json!([
                {"role": "system", "content": "Return only one valid JSON value."},
                {"role": "user", "content": text}
            ])
        } else {
            serde_json::json!([{"role": "user", "content": text}])
        };
        self.send_chat_body(serde_json::json!({
            "model": self.model,
            "messages": messages,
            "response_format": {"type": "json_object"},
            "stream": false,
        }))
        .await
    }

    async fn structured_output(
        &self,
        text: &str,
        schema: &StructuredOutputSchema,
    ) -> Result<String, AiError> {
        let text = AiGuardrails::prepare(text)?;
        if !self.json_schema_supported() {
            return Err(self.unsupported(if self.capabilities.json_schema {
                "JSON Schema output for this DeepSeek model"
            } else {
                "native JSON Schema structured output"
            }));
        }
        if self.mode.is_mock() {
            return mock::structured_response(schema);
        }
        if self.preset == Preset::DeepSeek {
            return deepseek::structured_output(self, &text, schema).await;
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
            },
            "stream": false,
        }))
        .await
    }
}

fn response_size_error() -> AiError {
    AiError::ApiError(format!(
        "OpenAI-compatible response exceeds {MAX_RESPONSE_BYTES} bytes"
    ))
}

/// Drops the configured endpoint from a transport error, matching the native
/// providers and the redacted `Debug` output of this adapter.
fn redacted_transport_error(error: reqwest::Error) -> AiError {
    AiError::request(error)
}

#[cfg(test)]
#[path = "openai_compatible_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "openai_compatible/presets_tests.rs"]
mod presets_tests;

#[cfg(test)]
#[path = "openai_compatible/incomplete_tests.rs"]
mod incomplete_tests;
