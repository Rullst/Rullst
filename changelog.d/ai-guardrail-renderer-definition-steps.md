### Security

- `rullst-ai`: the guardrail's image check also reads the text with the
  link reference definition steps of more renderers applied as they are
  written, including definitions a renderer keeps or partly gives back as
  text, definitions removed repeatedly or inside list items, and blank
  lines between list items; U+2424 now counts as white space before an
  image's target. Text that such a renderer shows as a remote image is
  refused with `AiError::BlockedByFirewall("data_exfiltration")`, and so is
  text for which these readings cannot be made within their bounds.
  Measured on the sources of 1,364 crates.io package versions, this
  refuses no Markdown section, rustdoc comment block or `.rs` file that
  the guardrail accepted before.
