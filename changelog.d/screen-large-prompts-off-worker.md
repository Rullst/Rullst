### Fixed

- One large prompt no longer holds up the other requests of an async worker
  thread while the AI guardrail reads it. The async calls of `rullst-ai`
  (clients, built-in providers, `StatefulChat`, `RagPipeline`,
  `AdaptiveAiEvaluator`) read text over 2 KiB, a chat's messages counted
  together, on a thread of its own, at most one per available CPU at a time;
  further ones wait in arrival order. The verdicts and the synchronous
  `AiGuardrails` functions are unchanged.
- `ai_firewall_middleware` of `rullst-security` inspects a body over 64 KiB
  on Tokio's blocking pool, in the places `RaspSecurityLayer` already used.
  A body whose inspection does not finish is refused with `503`.
