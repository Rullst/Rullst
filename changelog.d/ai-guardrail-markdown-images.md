### Security

- `rullst-ai`: the guardrail (`AiGuardrails`, used by every `AiClient` call, the
  built-in providers, RAG context selection and the reply check of
  `StatefulChat`) reads Markdown images in the text as a Markdown renderer
  reads it. A text in which a CommonMark renderer shows an image from a remote
  address is refused with `AiError::BlockedByFirewall("data_exfiltration")` in
  cases that 13.0 accepted. Applications that render model replies or
  retrieved passages as Markdown should upgrade.
