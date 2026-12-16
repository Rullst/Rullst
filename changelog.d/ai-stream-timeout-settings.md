### Added

- `with_stream_idle_timeout` and `with_stream_total_timeout` on
  `AnthropicProvider`, `GeminiProvider` and `OpenAiCompatibleProvider` set the
  stream idle timeout (how long one read of a streamed body may wait; the
  request timeout by default) and the stream total timeout (how long a whole
  streamed reply may take; 10 minutes by default, or the request timeout when
  that is longer).
