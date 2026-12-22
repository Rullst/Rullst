### Security

- `rullst-ai`: the guardrail's image check also finds link reference
  definitions that exist only once a renderer has set `<code>` elements and
  HTML or fenced blocks aside, and image tags that exist only once a
  renderer has decoded decimal character references and backslash escapes
  in its output. Text that such a renderer shows as a remote image is now
  refused with `AiError::BlockedByFirewall("data_exfiltration")`.
- `rullst-ai`: the guardrail also refuses, as `data_exfiltration`, text from
  which a renderer that does not escape quotation marks in labels,
  destinations, titles, table headings or code languages, or that accepts
  attribute lists in braces, would write an attribute that loads a remote
  address or runs a script when the output is shown, and a construct that
  one renderer writes as an embedded frame.
