### Added

- `[security] waf_body_exempt_fields` exempts single body fields from the
  Core WAF's body signatures, by route:
  `waf_body_exempt_fields = { "/profile" = ["bio"], "/posts/{id}/edit" = ["body"] }`.
  The body is still read and inspected; only the value of a listed field is
  skipped, in a URL-encoded form, in the string of a top-level key of a JSON
  object and in a text field read with `rullst::uploads::Multipart`. Nothing
  is exempt when the request leaves a doubt about the field: a name sent
  twice or percent-encoded, a name in another case, a nested JSON key, a
  value that is not a string, a body that does not parse or does not match
  its `Content-Type`, and `text/*` or XML bodies. Field names, every other
  field, the size and encoding checks, the query string, cookies and CSRF are
  unchanged. `deploy:doctor` accepts the key and `cargo rullst upgrade` names
  it beside `waf_body_exempt_paths`.
- Routes in `[security] waf_body_exempt_paths` and `waf_body_exempt_fields`
  may hold `{name}` parameters, as the router writes them
  (`/posts/{id}/edit`), so an edit route can be exempted. A parameter stands
  for exactly one segment that is neither empty nor `.` or `..`; there is no
  wildcard, and at least one segment must be literal. Start-up now fails when
  two entries can match the same request path, such as `/posts/new` and
  `/posts/{id}`.
