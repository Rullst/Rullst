### Security

- `rullst-ai`: the guardrail's image check also reads the text as
  renderers that remove parts of it before parsing do: without certain
  control characters, without link reference definition lines, and
  without some blank lines around lists. Text that such a renderer shows as a remote
  image is now refused with `AiError::BlockedByFirewall("data_exfiltration")`.
  Measured on the sources of 1,364 crates.io package versions, this
  refuses no Markdown section, rustdoc comment block or `.rs` file that
  the guardrail accepted before.
