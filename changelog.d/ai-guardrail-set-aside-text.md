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
  Fenced blocks of backticks at the left margin with a language name or
  nothing else behind them, and code spans outside brackets, are not
  judged for these attributes; an indented fenced block, such as one in a
  list item, is, and so is one where renderers may disagree about where it
  starts or ends. Text about HTML beside a link and code outside such a
  block can be refused as well: 4 of 19,837 Markdown sections from npm
  packages, none of 48,678 Markdown sections and 24 of 5,500 whole `.rs`
  files from crates.io packages that the guardrail
  accepted before.
