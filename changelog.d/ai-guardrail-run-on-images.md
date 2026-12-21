### Security

- `rullst-ai`: the guardrail now also refuses, with
  `AiError::BlockedByFirewall("data_exfiltration")`, a Markdown image
  without its own `(…)` destination when a later `]` that closes no bracket
  opened after the image is followed, after optional white space or line
  breaks, by a destination that is not certainly local or by a reference
  label that could name a remote link reference definition. Brackets are
  paired with and without backslash escapes and with and without code
  spans, HTML tags and `$…$` hiding them, and a label right after the
  image's own (`![a][b](…)`) counts too. Text such as `[![logo]](https://…)`,
  `[see vec![x] here](https://…)` or `vec![x] (https://…)` is now refused;
  bracketed text and links after an image whose brackets pair, such as
  `vec![x] and [docs](https://…)`, are accepted as before.
