### Security

- `rullst-ai`: the guardrail's image check reads texts of at most 64 KiB,
  so its time stays bounded. A longer text that holds `![` or an image tag
  in any of the check's readings is now refused with
  `AiError::BlockedByFirewall("data_exfiltration")` without its images
  being read; one that holds neither is not refused for its length. Under
  the bound
  the slowest text found takes about 0.12 s in a release build (among
  1,812 generated shapes of 64 KiB); a longer text costs at most
  about 150 ms per MiB. Measured on the sources of 1,364 crates.io package
  versions, this refuses no Markdown section or rustdoc comment block and
  46 of 5,500 whole `.rs` files (those over 64 KiB with `#![…]` or
  `vec![…]`) that the guardrail accepted before.
