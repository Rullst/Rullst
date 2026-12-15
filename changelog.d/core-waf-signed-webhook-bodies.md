### Fixed
- `rullst-core`: in staging and production the WAF refused a signed webhook
  with `403` before its signature was checked whenever a string of the event
  matched a body signature, such as a payer's name `ACME; cat food` or an
  address line `x'--`; the provider redelivers the same bytes, so every
  delivery of that event was lost (present in 13.0.0). A request that the
  machine-endpoint policy matches as `MachineEndpoint::signed_webhook` is now
  authenticated in the WAF step, before the body rules: when the verifier
  accepts it, its body is passed on without inspection (the signature
  authenticates those bytes), and when it refuses it, the answer is the
  machine endpoint's `401`. This is the one case in which 13.1 accepts a
  request 13.0.0 refused, and only after Core authenticated it. The path,
  query string, cookies, `Referer` and `User-Agent` of such a request stay
  inspected, and the body stays bounded at 1 MiB. Bodies of every other
  request stay inspected, including routes listed only in
  `[security] csrf_signed_webhook_paths`, whose signature only the handler
  checks, and address-token, bearer and mutual-TLS machine endpoints: for a
  `csrf_signed_webhook_paths` webhook, list the path in
  `waf_body_exempt_paths` as well or register it as a `signed_webhook`
  machine endpoint. `waf_middleware` mounted by hand does the same when the
  request carries the `MachineEndpointPolicy` extension.
