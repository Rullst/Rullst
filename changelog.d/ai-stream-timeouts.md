### Fixed

- A stream from `AnthropicProvider`, `GeminiProvider` or
  `OpenAiCompatibleProvider` (DeepSeek, Ollama) was bounded by the whole-request
  deadline (`with_request_timeout`, 30 seconds by default), so every healthy
  stream that lasted longer failed with a timeout after part of the reply had
  reached the sink, and raising the deadline to allow long streams raised the
  time a stalled stream could hang by the same amount. A stream now waits for
  its response headers up to the request timeout, for each read of the body up
  to the stream idle timeout (the request timeout by default) and for the whole
  reply up to the stream total timeout (10 minutes by default, or the request
  timeout when that is longer). Passing a bound is still
  `AiError::RequestError` with `is_timeout()`, and its text names the bound. An
  error status whose body does not arrive within the idle timeout is returned
  without the provider's message. Non-streaming requests are unchanged.
