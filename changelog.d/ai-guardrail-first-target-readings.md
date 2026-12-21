### Security

- `rullst-ai`: when the guardrail judges text after a Markdown image as its
  destination or reference, it now judges every `]` after the image in the
  same paragraph, not only the first, whatever stands between; an image
  inside a code span is skipped there only when renderers pair that span
  alike. More text with an image and a remote link in one paragraph is
  refused with `AiError::BlockedByFirewall("data_exfiltration")`, such as
  `![logo](logo.png) and [site](https://…)`. Measured on the sources of
  1,369 crates.io package versions, the rule refuses 22 of 48,890 Markdown
  sections and 361 of 5,500 whole `.rs` files (346 of them generated
  `web-sys` bindings) that the guardrail accepts without it.
