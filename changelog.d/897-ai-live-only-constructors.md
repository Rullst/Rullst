### Added

- `rullst-ai` now exposes `is_mock_key` and live-only provider constructors
  (`OpenAiProvider::try_live`, `GeminiProvider::try_live`,
  `AnthropicProvider::try_live`, `OpenAiCompatibleProvider::deepseek_live`,
  `OpenAiCompatibleProvider::ollama_live`,
  `OpenAiCompatibleProvider::try_cloud_live`, and
  `OpenAiCompatibleProvider::try_local_with_bearer_live`) that return
  `AiError::ConfigError` on empty or `mock_*` values, allowing applications that
  accept end-user credentials to reject offline mock keys.
