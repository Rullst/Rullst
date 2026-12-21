### Security

- `rullst-ai`: the guardrail now judges more of the text after a Markdown
  image as a possible destination or reference of that image, and refuses
  it with `AiError::BlockedByFirewall("data_exfiltration")` when that
  destination is not certainly local or the reference could name a remote
  link reference definition. This covers a later `]` that closes no bracket
  opened after the image, a label right after the image's own, and the
  first `](` or `]` before a `[` after the image in the same paragraph
  (code spans, HTML tags and `$…$` excluded), whether or not the image has
  its own local destination. White space, line breaks and block quote
  markers may stand before the destination or reference. A `]` inside an
  image label followed by white space and `(` now makes the label unclear,
  and white space between the two slashes of a `//` address counts as an
  address. Text such as `[![logo](logo.png)](https://…)`,
  `[![logo]](https://…)`, `vec![x] (https://…)` and
  `use vec![x] and see [docs](https://…)` in one paragraph is now refused;
  an image and a link in different paragraphs, or with the image in a code
  span, are accepted as before.
