### Security
- `rullst-core`: the Core WAF passed injection signatures in a JSON body that
  `serde_json::Value` cannot parse but a typed handler (`Json<T>`) still
  reads. Affected: 13.0.0 (earlier releases were not checked), in staging and
  production, on routes that take a JSON body. Such a body was inspected only as raw
  text, where a string written with JSON escapes (`\u003Cscript\u003E`,
  `\u0027 or \u00271\u0027=\u00271`) shows no signature, so adding one field
  that `Value` refuses and the handler ignores (`"n":1e999`, a lone
  surrogate escape, more than 128 nested levels) or a second document after
  the first let any SQL, script, shell or traversal signature through. The
  WAF now also reads every JSON string of such a body, decodes its escapes
  and inspects it; a body with a signature in a decoded string is refused
  with `403`. This applies under every `[app] behavior` setting, because
  compatibility does not override a security fix. A body without a signature
  is not affected, whether or not it is valid JSON. If a route must accept
  such text, list its exact path in `[security] waf_body_exempt_paths`. The
  WAF remains a backstop: parameterized SQL and output encoding are the
  defenses.
