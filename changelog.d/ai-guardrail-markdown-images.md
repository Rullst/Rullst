### Security

- `rullst-ai`: the guardrail (`AiGuardrails`, used by every `AiClient` call, the
  built-in providers, RAG context selection and the reply check of
  `StatefulChat`) refuses a Markdown image that a renderer could load from a
  remote address in more texts. The text is now parsed with a CommonMark
  parser (`pulldown-cmark`, a new dependency of `rullst-ai`), as plain
  CommonMark, with the GitHub Flavored Markdown extensions and with every
  extension of that parser, and an image with a remote destination in any of
  these readings is refused. A second reader refuses too when it cannot
  classify an image's label or destination, and refuses any text that holds
  both an image and a link reference definition with a remote destination,
  whatever their labels. Code is no longer exempt: 13.0
  skipped images and link reference definitions that it read as code. This is
  deliberate and has a cost: a prompt, retrieved passage or reply that quotes
  a remote image as an example, such as
  `` `![alt](https://example.com/a.png)` ``, now fails with
  `AiError::BlockedByFirewall("data_exfiltration")`. An image whose label
  holds code, math, raw HTML, a nested link or an escaped bracket is refused
  when any link or image destination in the text is remote. Applications that
  render model replies or retrieved passages as Markdown should upgrade.
