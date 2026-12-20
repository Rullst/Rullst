### Security

- `rullst-ai`: the guardrail now inspects raw HTML images, which it ignored:
  a start tag of `img`, `image`, `source`, `input`, `video` or `audio`
  anywhere in the text (also in code and HTML comments) whose attribute
  named `src`, `srcset`, `href`, `poster` or ending in one of these
  (`lowsrc`, `data-src`, `xlink:href`) holds a value with a `:` (any scheme,
  `data:` included) or a `//` or backslash authority, as written or after
  HTML character references, is refused with
  `AiError::BlockedByFirewall("data_exfiltration")`, as a remote Markdown
  image is. A tag runs to where the HTML tokenizer ends it, or to the end of
  the text when left open, and its pairs are read with any quoting or none,
  any case, line breaks and `/` between attributes, and also inside another
  attribute's value. More than 64 source pairs in a tag, a value over
  4 KiB and more than 64 such tags in a text are refused. A prompt, retrieved passage or model reply that
  13.0 accepted with a remote HTML image, including one quoted as an
  example in code, now fails. Other elements, CSS `url()` and `<meta>`
  refresh are not inspected: an application that renders replies as HTML
  must still sanitize them. The inspection has no setting to turn it off:
  an application that must pass text with remote image tags through the
  guardrail, for example an HTML e-mail relayed to a model, must strip or
  rewrite those tags before calling it.
