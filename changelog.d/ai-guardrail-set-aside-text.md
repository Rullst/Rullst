### Security

- `rullst-ai`: the guardrail's image check also finds link reference
  definitions that exist only once a renderer has set `<code>` elements and
  HTML or fenced blocks aside, and image tags that exist only once a
  renderer has decoded decimal character references and backslash escapes
  in its output. Text that such a renderer shows as a remote image is now
  refused with `AiError::BlockedByFirewall("data_exfiltration")`.
