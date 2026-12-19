### Added

- `AnthropicProvider::with_truncated_replies` and
  `OpenAiCompatibleProvider::with_truncated_replies` (also on the DeepSeek
  and Ollama presets) return a reply cut at the output token limit from
  `chat_with_usage` as the partial text, marked by the new
  `ChatCompletion::is_truncated`, instead of failing with
  `AiError::ApiError`. The opt-in is off by default, so nothing changes for
  existing code; the methods that return plain text and streams still fail,
  and a context-window, refusal or content-filter stop stays an error. In
  offline mock mode an opted-in provider cuts its reply to as many words as
  the output token limit and marks it truncated. Custom providers mark an
  answer with `ChatCompletion::with_truncated`.
