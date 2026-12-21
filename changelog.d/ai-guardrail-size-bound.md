### Security

- `rullst-ai`: the guardrail's image check reads texts of at most 64 KiB.
  Reading images takes time in proportion to the text, more than 1 s of
  CPU per MiB for text written to be slow, on the caller's async task, and
  prompts had no size bound. A longer text that holds `![` or an image tag
  in any of the check's readings is now refused with
  `AiError::BlockedByFirewall("data_exfiltration")` without its images
  being read; one that holds neither is judged as before. The worst text
  found costs about 0.1 s at 64 KiB, and about 25 ms per MiB above it.
  Measured on the sources of 1,364 crates.io package versions, this
  refuses no Markdown section or rustdoc comment block and 46 of 5,500
  whole `.rs` files (those over 64 KiB with `#![…]` or `vec![…]`) that the
  guardrail accepted before.
