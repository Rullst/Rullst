//! Provider-agnostic AI interfaces with mandatory outbound guardrails.

use async_trait::async_trait;
use std::sync::Arc;

mod audit_delivery;
mod auto;
mod client;
mod durable_audit;
mod egress;
mod egress_fetch;
mod egress_host;
mod error;
mod evaluation;
/// Mandatory prompt-injection detection and outbound PII masking.
pub mod guardrails;
/// Bounded tenant-aware conversational memory and orchestration.
pub mod memory;
mod mock;
/// Individual AI model API provider clients.
pub mod providers;
/// RAG prompt building utilities.
pub mod rag;
mod streaming;
mod structured;
/// Function-calling and tool schema utilities.
pub mod tools;
mod usage;
mod vector;
mod vision;

pub use audit_delivery::{
    AuditDeliveryClient, AuditDeliveryError, AuditDeliveryMode, AuditDeliveryReceipt,
    AuditRetryPolicy,
};
pub use auto::AutoAiConfig;
pub use client::{AiClient, ChatBuilder};
pub use durable_audit::{
    DurableAuditError, DurableAuditRepair, DurableAuditSnapshot, MAX_AI_AUDIT_BYTES,
    MAX_AI_AUDIT_RECORDS,
};
pub use egress::{EgressPolicy, EgressPolicyError, ValidatedEgressUrl};
pub use egress_fetch::{
    EgressFetchError, EgressFetcher, EgressResolver, FetchedResource, SystemEgressResolver,
};
pub use error::{AiError, AiHttpError, AiJsonError, AiRequestError};
pub use evaluation::{
    AdaptiveAiEvaluator, AiEvaluationDecision, AiEvaluationError, AiEvaluationObservation,
    AiEvaluationOutcome, AiEvaluationPolicy, AiEvaluationReport, AiEvaluationStatus,
    AiEvaluationStrategy, AiEvaluationTurn,
};
pub use guardrails::{AiGuardrails, GuardrailReport, PromptThreat};
use guardrails::{prepare_messages, prepare_text};
pub use memory::{
    ChatHistory, ChatMemory, ChatMemoryConfig, ChatMemoryEntry, ChatMemoryError, ChatTurn,
    ConversationId, InMemoryChatMemory, StatefulChat, StatefulChatError,
};
#[cfg(feature = "sql-memory")]
pub use memory::{SqlChatBackend, SqlChatMemory};
pub use mock::is_mock_key;
pub use streaming::{
    AiCancellation, AiStreamSink, StreamLimits, StreamSummary, StreamingAiClient,
    StreamingAiProvider,
};
pub use structured::StructuredOutputSchema;
pub use tools::*;
pub use usage::{ChatCompletion, TokenUsage};
pub use vector::{VectorDocument, VectorIndex, cosine_similarity};
pub use vision::{LocalImagePolicy, MAX_VISION_IMAGE_BYTES, VisionInputError};

/// A message in a chat completion prompt context.
///
/// Two messages are equal when their role and content are; the mark of
/// [`Message::stored`] counts neither for equality nor in the serialized form.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, Eq)]
#[non_exhaustive]
pub struct Message {
    /// The message role: `system`, `user`, or `assistant`.
    pub role: String,
    /// The textual message content.
    pub content: String,
    /// Set by [`Message::stored`].
    #[serde(skip)]
    stored: bool,
}

impl PartialEq for Message {
    fn eq(&self, other: &Self) -> bool {
        self.role == other.role && self.content == other.content
    }
}

/// Level of JSON response support exposed by a provider transport.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum JsonCapability {
    /// The provider transport has no JSON-specific request path.
    Unsupported,
    /// JSON is requested through prompt instructions without a native response mode.
    PromptOnly,
    /// The provider request selects a native JSON response mode.
    NativeMode,
}

/// Machine-readable capability contract for an [`AiProvider`].
///
/// The struct is `#[non_exhaustive]` since 13.0.0-alpha.6: a custom provider
/// starts from [`ProviderCapabilities::PORTABLE`] or
/// [`ProviderCapabilities::NONE`] and sets the fields it supports
/// (`let mut capabilities = ProviderCapabilities::NONE; capabilities.text = true;`).
///
/// A `true` value means that the Rullst transport implements the capability. It
/// does not guarantee that every model configured behind that provider accepts
/// it. Model-specific rejection is returned as [`AiError::UnsupportedCapability`]
/// or a provider API error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct ProviderCapabilities {
    /// Single-prompt text generation.
    pub text: bool,
    /// Multi-turn chat messages.
    pub chat: bool,
    /// Text embeddings.
    pub embeddings: bool,
    /// Image input with a text prompt.
    pub vision: bool,
    /// JSON response mode available through the transport.
    pub json: JsonCapability,
    /// Provider-requested JSON Schema enforcement.
    pub json_schema: bool,
    /// Incremental streaming responses.
    pub streaming: bool,
    /// Provider-native tool/function calling and guarded dispatch.
    pub tools: bool,
    /// A Rullst-configured request deadline.
    pub request_timeout: bool,
    /// Automatic transport retry policy.
    pub retries: bool,
    /// An explicit cancellation token or handle beyond dropping the request future.
    pub explicit_cancellation: bool,
}

impl ProviderCapabilities {
    /// Capabilities required directly by the portable provider trait plus its
    /// prompt-only JSON fallback.
    pub const PORTABLE: Self = Self {
        text: true,
        chat: true,
        embeddings: true,
        vision: false,
        json: JsonCapability::PromptOnly,
        json_schema: false,
        streaming: false,
        tools: false,
        request_timeout: false,
        retries: false,
        explicit_cancellation: false,
    };

    /// Empty capability set, used when a fallback chain contains no providers.
    pub const NONE: Self = Self {
        text: false,
        chat: false,
        embeddings: false,
        vision: false,
        json: JsonCapability::Unsupported,
        json_schema: false,
        streaming: false,
        tools: false,
        request_timeout: false,
        retries: false,
        explicit_cancellation: false,
    };

    fn union(self, other: Self) -> Self {
        let json = match (self.json, other.json) {
            (JsonCapability::NativeMode, _) | (_, JsonCapability::NativeMode) => {
                JsonCapability::NativeMode
            }
            (JsonCapability::PromptOnly, _) | (_, JsonCapability::PromptOnly) => {
                JsonCapability::PromptOnly
            }
            _ => JsonCapability::Unsupported,
        };
        Self {
            text: self.text || other.text,
            chat: self.chat || other.chat,
            embeddings: self.embeddings || other.embeddings,
            vision: self.vision || other.vision,
            json,
            json_schema: self.json_schema || other.json_schema,
            streaming: self.streaming || other.streaming,
            tools: self.tools || other.tools,
            request_timeout: self.request_timeout || other.request_timeout,
            retries: self.retries || other.retries,
            explicit_cancellation: self.explicit_cancellation || other.explicit_cancellation,
        }
    }
}

impl Message {
    /// Creates a message with another role. Prefer [`Message::system`],
    /// [`Message::user`] and [`Message::assistant`]; the struct is
    /// `#[non_exhaustive]` since 13.0.0-alpha.6, so code outside this crate
    /// builds it with these constructors.
    pub fn new(role: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            role: role.into(),
            content: content.into(),
            stored: false,
        }
    }

    /// Creates a system instruction message.
    pub fn system(content: impl Into<String>) -> Self {
        Self::new("system", content)
    }

    /// Creates a user message.
    pub fn user(content: impl Into<String>) -> Self {
        Self::new("user", content)
    }

    /// Creates an assistant response message.
    pub fn assistant(content: impl Into<String>) -> Self {
        Self::new("assistant", content)
    }

    /// Marks a message of an earlier turn that the application stored and now
    /// sends again (since 13.1.0-rc.2).
    ///
    /// The guardrail judges it like any other message. When it refuses the
    /// text, the request goes on with a fixed placeholder of the same role in
    /// its place, instead of failing with [`AiError::BlockedByFirewall`]: a
    /// text stored before the guardrail learned to refuse it would otherwise
    /// fail every later turn of its conversation. The refused text does not
    /// reach the provider, and a `tracing` event of target
    /// `rullst_ai::guardrail` gives the reason code and the number of
    /// messages replaced, without their text.
    ///
    /// The mark has no effect on a `system` message: a refused instruction
    /// fails the call, because the model must not answer without it. It has
    /// none on the new part of a request either: the last `user` message and
    /// everything after it fail the call when refused, and so does any refused
    /// message of a request without a `user` message.
    ///
    /// A custom [`AiProvider`] that rebuilds messages with [`Message::new`]
    /// before it passes them to another provider loses the mark.
    ///
    /// ```
    /// use rullst_ai::Message;
    ///
    /// let request = [
    ///     Message::system("Answer concisely."),
    ///     Message::user("How do I show a logo?").stored(),
    ///     Message::assistant("Use an `img` element.").stored(),
    ///     Message::user("And a caption?"),
    /// ];
    /// assert_eq!(request[1], Message::user("How do I show a logo?"));
    /// ```
    #[must_use]
    pub fn stored(mut self) -> Self {
        self.stored = true;
        self
    }
}

/// Low-level provider service interface.
///
/// `AiClient` is the application-facing API and always applies mandatory guardrails. Built-in
/// implementations also guard direct trait calls so their transport paths cannot bypass them.
#[async_trait]
pub trait AiProvider: Send + Sync {
    /// Stable provider identifier used in capability errors.
    fn provider_name(&self) -> &'static str {
        "custom"
    }

    /// Reports the transport capabilities implemented by this provider.
    ///
    /// Custom providers receive the portable default because `prompt`, `chat`,
    /// and `embed` are required trait methods. Override this method when one of
    /// those methods deliberately returns `UnsupportedCapability` or when the
    /// implementation adds native capabilities.
    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities::PORTABLE
    }

    /// Generates a response for a single text prompt.
    async fn prompt(&self, text: &str) -> Result<String, AiError>;

    /// Generates a response for a multi-turn conversational chat.
    async fn chat(&self, messages: &[Message]) -> Result<String, AiError>;

    /// Like [`Self::chat`], plus the token usage the provider reported (v13).
    ///
    /// The default reports no usage. Built-in providers override it with the
    /// counts from their response; they never estimate missing counts.
    async fn chat_with_usage(&self, messages: &[Message]) -> Result<ChatCompletion, AiError> {
        self.chat(messages)
            .await
            .map(|text| ChatCompletion::new(text, None))
    }

    /// Generates an embedding for the input text.
    async fn embed(&self, text: &str) -> Result<Vec<f32>, AiError>;

    /// Generates a response for text plus an image when the provider supports vision.
    async fn prompt_with_image(&self, text: &str, _image_bytes: &[u8]) -> Result<String, AiError> {
        prepare_text(text).await?;
        Err(AiError::UnsupportedCapability {
            provider: self.provider_name(),
            capability: "vision",
        })
    }

    /// Requests valid JSON without making a JSON Schema conformance claim.
    async fn prompt_json(&self, text: &str) -> Result<String, AiError> {
        let text = prepare_text(text).await?;
        let prompt = format!(
            "Return only one valid JSON value without Markdown or commentary.\n\nInput:\n{text}"
        );
        self.prompt(&prompt).await
    }

    /// Requests provider-enforced JSON Schema output.
    async fn structured_output(
        &self,
        text: &str,
        _schema: &StructuredOutputSchema,
    ) -> Result<String, AiError> {
        prepare_text(text).await?;
        Err(AiError::UnsupportedCapability {
            provider: self.provider_name(),
            capability: "native JSON Schema structured output",
        })
    }
}

/// Tries providers in order after applying the same mandatory guardrail pipeline once.
pub struct FallbackProvider {
    providers: Vec<Arc<dyn AiProvider>>,
}

impl FallbackProvider {
    /// Creates an ordered provider fallback chain.
    pub fn new(providers: Vec<Arc<dyn AiProvider>>) -> Self {
        Self { providers }
    }

    fn no_provider_error(last_error: Option<AiError>) -> AiError {
        last_error.unwrap_or_else(|| AiError::ConfigError("no AI providers available".to_string()))
    }
}

#[async_trait]
impl AiProvider for FallbackProvider {
    fn provider_name(&self) -> &'static str {
        "fallback chain"
    }

    fn capabilities(&self) -> ProviderCapabilities {
        self.providers
            .iter()
            .fold(ProviderCapabilities::NONE, |capabilities, provider| {
                capabilities.union(provider.capabilities())
            })
    }

    async fn prompt(&self, text: &str) -> Result<String, AiError> {
        let text = prepare_text(text).await?;
        let mut last_error = None;
        for provider in &self.providers {
            match provider.prompt(&text).await {
                Ok(response) => return Ok(response),
                Err(error) => last_error = Some(error),
            }
        }
        Err(Self::no_provider_error(last_error))
    }

    async fn chat(&self, messages: &[Message]) -> Result<String, AiError> {
        let messages = prepare_messages(messages).await?;
        let mut last_error = None;
        for provider in &self.providers {
            match provider.chat(&messages).await {
                Ok(response) => return Ok(response),
                Err(error) => last_error = Some(error),
            }
        }
        Err(Self::no_provider_error(last_error))
    }

    /// Tries each provider in order and moves to the next one after any
    /// error, like `chat`, and returns the first reply with its token usage.
    async fn chat_with_usage(&self, messages: &[Message]) -> Result<ChatCompletion, AiError> {
        let messages = prepare_messages(messages).await?;
        let mut last_error = None;
        for provider in &self.providers {
            match provider.chat_with_usage(&messages).await {
                Ok(response) => return Ok(response),
                Err(error) => last_error = Some(error),
            }
        }
        Err(Self::no_provider_error(last_error))
    }

    /// Uses the first provider that supports embeddings and returns its error.
    /// Vectors from different models are not comparable, so a failure never
    /// falls back to another embedding model; only providers that report
    /// `UnsupportedCapability` are skipped.
    async fn embed(&self, text: &str) -> Result<Vec<f32>, AiError> {
        let text = prepare_text(text).await?;
        let mut last_error = None;
        for provider in &self.providers {
            match provider.embed(&text).await {
                Err(error @ AiError::UnsupportedCapability { .. }) => last_error = Some(error),
                result => return result,
            }
        }
        Err(Self::no_provider_error(last_error))
    }

    async fn prompt_with_image(&self, text: &str, image_bytes: &[u8]) -> Result<String, AiError> {
        let text = prepare_text(text).await?;
        let mut last_error = None;
        for provider in &self.providers {
            match provider.prompt_with_image(&text, image_bytes).await {
                Ok(response) => return Ok(response),
                Err(error) => last_error = Some(error),
            }
        }
        Err(Self::no_provider_error(last_error))
    }

    async fn prompt_json(&self, text: &str) -> Result<String, AiError> {
        let text = prepare_text(text).await?;
        let mut last_error = None;
        for provider in &self.providers {
            match provider.prompt_json(&text).await {
                Ok(response) => return Ok(response),
                Err(error) => last_error = Some(error),
            }
        }
        Err(Self::no_provider_error(last_error))
    }

    async fn structured_output(
        &self,
        text: &str,
        schema: &StructuredOutputSchema,
    ) -> Result<String, AiError> {
        let text = prepare_text(text).await?;
        let mut last_error = None;
        for provider in &self.providers {
            match provider.structured_output(&text, schema).await {
                Ok(response) => return Ok(response),
                Err(error) => last_error = Some(error),
            }
        }
        Err(Self::no_provider_error(last_error))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests;
