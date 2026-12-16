### Security

- `rullst-ai`: the guardrail (`AiGuardrails`, used by every `AiClient` call, the
  built-in providers, RAG context selection and the reply check of
  `StatefulChat`) refuses a Markdown image with a remote destination wherever
  it stands in the text, inside a code span, a code block or a table cell
  too. 13.0 skipped images and link reference definitions that it read as
  code. What a renderer shows as code depends on that renderer, so nothing is
  exempt any more. This is deliberate and has a cost: a prompt, retrieved
  passage or reply that quotes a remote image as an example, such as
  `` `![alt](https://example.com/a.png)` ``, now fails with
  `AiError::BlockedByFirewall("data_exfiltration")`. An image whose label
  holds code, math, raw HTML, a nested link or an escaped bracket is refused
  when any link or image destination in the text is remote. Applications that
  render model replies or retrieved passages as Markdown should upgrade.
