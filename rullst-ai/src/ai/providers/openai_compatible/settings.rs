//! The model and timeout settings of a configured OpenAI-compatible provider.

use super::{OpenAiCompatibleProvider, validate_model};
use crate::ai::AiError;
use std::time::Duration;

impl OpenAiCompatibleProvider {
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

    /// Sets the request timeout (30 seconds by default), which bounds every
    /// live non-streaming request from start to end.
    ///
    /// A stream is bounded differently since 13.1 (13.0 bounded a whole
    /// stream by this timeout): its response headers must arrive within this
    /// timeout; unless [`Self::with_stream_idle_timeout`] sets another, each
    /// read of its body must also return within it; and unless
    /// [`Self::with_stream_total_timeout`] sets another, a timeout longer than
    /// ten minutes is also the stream total timeout.
    #[must_use]
    pub fn with_request_timeout(mut self, request_timeout: Duration) -> Self {
        self.request_timeout = request_timeout;
        self
    }

    /// Sets how long a stream may wait for each read of its body, the first
    /// one included (13.1). It defaults to the request timeout, so a stream
    /// that stalls after its headers fails like a request that times out.
    /// A stream that passes it fails with an [`AiError::RequestError`] whose
    /// `is_timeout()` is true, even after part of the reply reached the sink.
    #[must_use]
    pub fn with_stream_idle_timeout(mut self, idle_timeout: Duration) -> Self {
        self.stream_timeouts = self.stream_timeouts.with_idle(idle_timeout);
        self
    }

    /// Sets the longest a stream may take from the request to the end of the
    /// reply (13.1): 10 minutes by default, or the request timeout when that
    /// is longer. It bounds a server that keeps sending data too slowly to
    /// pass the idle timeout. A stream that passes it fails with an
    /// [`AiError::RequestError`] whose `is_timeout()` is true.
    #[must_use]
    pub fn with_stream_total_timeout(mut self, total_timeout: Duration) -> Self {
        self.stream_timeouts = self.stream_timeouts.with_total(total_timeout);
        self
    }
}
