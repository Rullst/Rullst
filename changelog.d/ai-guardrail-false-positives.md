### Fixed

- `rullst-ai`: the guardrail (`AiGuardrails`, every `AiClient` call, RAG
  context selection and the reply check of `StatefulChat`) refused any text
  that held a Markdown image, or code such as `vec![a, b]` that reads like
  one, next to a link reference definition with a remote destination, such
  as a citation list (`[1]: https://…`), whatever their labels. It now
  refuses only an image whose label, or the label right after it, could name
  such a definition: labels are compared by their ASCII letters (case
  ignored) and digits, which label matching as CommonMark and GFM specify
  it does not change, so
  `vec![1]` beside `[1]: https://…` is still refused. A label with a
  non-ASCII character, a backslash, `&`, `%` or a bracket, and a definition
  that does not open its line, could still name any image, so these keep
  refusing every image beside a remote definition.
- `rullst-ai` and `rullst-security`: the guardrail, `LlmFirewall` and
  `ai_firewall_middleware` refused a Japanese name written with an
  ideographic variation selector, and every subdivision flag emoji other than
  those of England, Scotland and Wales, as `invisible_unicode` (a `400` from
  the middleware). One ideographic variation selector (U+E0100 to U+E01EF)
  directly after a CJK unified ideograph is now accepted, and so is a flag
  whose tag characters spell an ISO 3166-2 subdivision code of a built-in
  table of 5,046 codes (Texas, California, Paris and the others).
  Selectors anywhere else (two on one ideograph, after a letter, inside a
  phrase), tag runs that spell anything else, uppercase tag letters and the
  other invisible controls stay refused. An accepted sequence carries a
  choice among the listed codes or the 240 selectors per visible character,
  which a person does not see; the filters do not detect encoded
  instructions.
