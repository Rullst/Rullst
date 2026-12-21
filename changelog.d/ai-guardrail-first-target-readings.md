### Security

- `rullst-ai`: when the guardrail judges text after a Markdown image as its
  destination or reference, it now judges every `]` after the image in the
  same paragraph, not only the first, whatever stands between; an image
  inside a code span is skipped there only when renderers pair that span
  alike. White space before a target includes U+0002, U+0003 and U+001C to U+001F, and the
  image readers also read the text with its ignorable format characters
  kept. More text with an image and a remote link in one paragraph is
  refused with `AiError::BlockedByFirewall("data_exfiltration")`, such as
  `![logo](logo.png) and [site](https://…)`. Measured on the sources of
  1,364 crates.io package versions, the rule refuses 24 of 48,714 Markdown
  sections and 356 of 5,500 whole `.rs` files (344 of them generated
  `web-sys` bindings) that the guardrail accepts without it. The
  same-paragraph reading is narrower than the first-target rule it
  replaces: a label after a blank line, a `>` that does not open a line,
  and a target after a blank line inside a comment, tag, `$…$` or
  backticks no longer count as the image's target.
