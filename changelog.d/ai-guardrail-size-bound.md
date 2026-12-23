### Security

- `rullst-ai`: the guardrail's image check reads texts of at most 64 KiB,
  so its time stays bounded. A longer text that holds `![` or an image tag
  in any of the check's readings is now refused with
  `AiError::BlockedByFirewall("data_exfiltration")` without its images
  being read; one that holds neither is not refused for its length. Under
  the bound the slowest text found takes about 0.15 s in a release build
  (among 1,812 generated shapes of 64 KiB); for a longer text the slowest
  shape found takes less than 0.4 s per MiB. Both were measured on one laptop
  and are no guarantee. Measured on the sources of 1,364 crates.io package
  versions, this refuses no Markdown section or rustdoc comment block and
  46 of 5,500 whole `.rs` files (those over 64 KiB with `#![…]` or
  `vec![…]`) that the guardrail accepted before.
