//! The opt-in return of a chat reply cut at the output token limit (13.1).

use super::OpenAiCompatibleProvider;
use crate::ai::{AiError, AiProvider, ChatCompletion, Message, guardrails::prepare_messages, mock};

impl OpenAiCompatibleProvider {
    /// Returns a reply that reached the output token limit (`finish_reason`
    /// `length`) from [`AiProvider::chat_with_usage`] as a partial answer
    /// whose [`ChatCompletion::is_truncated`] is `true`, instead of failing
    /// (since 13.1; off by default, as in 13.0).
    ///
    /// Only `chat_with_usage` (and so
    /// [`ChatBuilder::send_with_usage`](crate::ai::ChatBuilder::send_with_usage))
    /// can mark the answer, so every method returning plain text (`prompt`,
    /// `chat`, `prompt_json`, `prompt_with_image`, `structured_output`) still
    /// fails with [`AiError::ApiError`] on such a reply, and so does a stream.
    /// A reply withheld by a content filter (`content_filter`) is always an
    /// error. In offline mode, with [`Self::with_max_tokens`], a reply of more
    /// words than the limit is cut to that many words and marked truncated.
    #[must_use]
    pub fn with_truncated_replies(mut self) -> Self {
        self.truncated_replies = true;
        self
    }

    /// The chat answer; a reply cut at the output token limit is returned
    /// marked only when `mark_truncated` is set (the caller can carry the
    /// mark) and the provider accepts truncated replies.
    pub(super) async fn completion(
        &self,
        messages: &[Message],
        mark_truncated: bool,
    ) -> Result<ChatCompletion, AiError> {
        let messages = prepare_messages(messages).await?;
        let accept_truncated = mark_truncated && self.truncated_replies;
        if self.mode.is_mock() {
            let text = mock::chat_response(self.provider_name(), &self.model, &messages);
            if !self.truncated_replies {
                return Ok(ChatCompletion::new(text, None));
            }
            let completion = mock::limited_chat_response(text, self.max_tokens);
            if completion.is_truncated() && !accept_truncated {
                return Err(AiError::ApiError(format!(
                    "{} reply is incomplete: the reply reached the output token limit \
                     (finish_reason length)",
                    self.provider_name()
                )));
            }
            return Ok(completion);
        }
        self.send_chat_completion(
            serde_json::json!({
                "model": self.model,
                "messages": messages,
                "stream": false,
            }),
            accept_truncated,
        )
        .await
    }
}

/// The message text of a Chat Completions reply. A truncated reply may stop
/// before any text (for example while a model reasons), and is then empty.
pub(super) fn reply_text(
    json: &serde_json::Value,
    truncated: bool,
    provider: &'static str,
) -> Result<String, AiError> {
    match super::super::support::openai_chat_content(json, provider) {
        Err(_) if truncated => Ok(String::new()),
        result => result,
    }
}
