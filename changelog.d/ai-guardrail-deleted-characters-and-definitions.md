### Security

- `rullst-ai`: the guardrail's image check also reads the text as
  renderers that remove parts of it first do: without C0 control
  characters other than tab and line feed, which some renderers delete
  before parsing (joining an image's `!`, brackets and destination),
  without lines that start like link reference definitions together with
  the blank lines after them, and without the blank lines that end a list
  holding a block quote line. Text that such a renderer shows as a remote
  image is now refused with `AiError::BlockedByFirewall("data_exfiltration")`.
  Measured on the sources of 1,364 crates.io package versions, this
  refuses no Markdown section, rustdoc comment block or `.rs` file that
  the guardrail accepted before.
