### Added

- `OpenAiCompatibleProvider::with_max_tokens` (also for the DeepSeek and Ollama
  presets) sets the most output tokens one reply may use: it is sent as
  `max_tokens` on every Chat Completions request, streaming or not, and as
  `max_output_tokens` on DeepSeek's JSON Schema request to `/responses`. Zero is
  raised to one. Without it no limit is sent, as in 13.0, so a reply that now
  fails at the server's default limit can be given more room.
