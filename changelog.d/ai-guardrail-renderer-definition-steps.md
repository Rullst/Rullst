### Security

- `rullst-ai`: the guardrail's image check also reads the text with the
  link reference definition steps of more renderers applied as they are
  written, to the text in its written case, including definitions a
  renderer keeps or partly gives back as text, definitions removed
  repeatedly or inside list items at any indentation, and blank lines
  between list items, also of a list holding a nested list; U+2424 now
  counts as white space before an image's target. Text that such a
  renderer shows as a remote image is refused with
  `AiError::BlockedByFirewall("data_exfiltration")`, and so is text for
  which these readings cannot be made within their bounds: more than three
  definitions holding a `!` (each combination of them kept and removed is
  read), or readings that with the text hold more than 256 KiB, which
  keeps the check's time within a few times that of one reading (about
  0.13 s for the slowest 64 KiB text found, in a release build). A text
  over about 50 KiB with an image, a definition and a quoted list can
  reach that bound (1 of 2,740 real Markdown files did). Measured on the
  sources of 1,364 crates.io package versions, this refuses 3 Markdown
  sections the guardrail accepted before (one changelog section, in three
  versions of a crate, whose nested list items hold fenced code with
  `vec![…]`) and no rustdoc comment block or `.rs` file.
