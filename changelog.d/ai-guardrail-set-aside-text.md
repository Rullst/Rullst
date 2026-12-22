### Security

- `rullst-ai`: the guardrail's image check also finds link reference
  definitions that exist only once a renderer has set `<code>` elements and
  HTML or fenced blocks aside, and image tags that exist only once a
  renderer has decoded decimal character references and backslash escapes
  in its output. Text that such a renderer shows as a remote image is now
  refused with `AiError::BlockedByFirewall("data_exfiltration")`.
- `rullst-ai`: the guardrail also refuses, as `data_exfiltration`, an
  attribute that loads a remote address or runs a script, including the
  names HTMX, Alpine.js, Vue and Angular read, where a renderer could
  write it from Markdown text: in a paragraph with a link or image, in
  braces, and on a line that opens a code block, table or directive. Image
  and figure directives, and a construct that one renderer writes as an
  embedded frame, are refused with a source that is not certainly local,
  and so is an `image` tag that holds a link or a web address.
  Text about HTML beside a link and code that builds HTML can be refused
  as well: 9 of 48,678 Markdown sections and 26 of 5,500 whole `.rs` files
  from crates.io packages that the guardrail accepted before.
