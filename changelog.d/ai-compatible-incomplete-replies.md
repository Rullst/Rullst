### Fixed

- `OpenAiCompatibleProvider` returned a non-streaming reply that stopped at the
  output token limit (`finish_reason` `length`) or that a content filter
  withheld (`content_filter`) as a complete answer, although its streaming path
  and `OpenAiProvider` refused it. This is the transport of the DeepSeek and
  Ollama presets and of Groq and a custom `OPENAI_BASE_URL` in
  `AiClient::auto()`. `chat`, `chat_with_usage`, `prompt`, `prompt_json`,
  `prompt_with_image` and `structured_output` now return `AiError::ApiError`
  (`<Provider> reply is incomplete: … (finish_reason length)`) instead of the
  partial text, and DeepSeek's JSON Schema output through `/responses` returns
  `AiError::ApiError` when the response `status` is `incomplete`. A call that
  returned truncated text in 13.0 now returns an error.
