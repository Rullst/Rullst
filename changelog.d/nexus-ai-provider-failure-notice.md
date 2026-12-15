### Changed

- `rullst-nexus`: when an AI provider is configured but does not answer (a
  revoked key, a quota, an outage), or the provider settings cannot be read,
  the Nexus AI assistant now says so (`The configured AI provider did not
  answer (...)` or `The AI provider configuration is incomplete or invalid`)
  and logs a warning with the provider names and the kind of failure, never
  the question or the provider's message. Before, it answered with the
  offline schema helper as if no provider were configured and logged nothing.
  The helper still answers when no provider is configured.
