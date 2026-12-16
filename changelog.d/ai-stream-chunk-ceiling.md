### Fixed

- `StreamingAiClient` accepts up to 65,536 non-empty chunks per streamed reply
  (`StreamLimits::default()` and the ceiling of `StreamLimits::try_new`), up
  from 4,096. OpenAI-compatible servers (DeepSeek, Ollama) send about one token
  per chunk, so a streamed reply longer than about 4,000 tokens failed with
  `AiError::StreamProtocol("output chunk count exceeds its limit")` after it had
  been delivered. The 2 MiB raw-response and output byte limits are unchanged
  and remain the resource bounds; on those servers the raw-response limit now
  ends a long reply before the chunk count does.
