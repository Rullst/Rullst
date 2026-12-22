### Added

- `[security] waf_max_body_bytes_in_flight`
  (`SecurityConfig::waf_max_body_bytes_in_flight`, unset by default) bounds
  the bytes of the request bodies the WAF holds at once while it reads,
  waits to screen and screens them. Bodies are counted frame by frame as
  their bytes arrive; a body whose next bytes would take the total over the
  setting is refused with `503`, `Retry-After: 5` and rule
  `body-screening-busy` and the rest is not kept, and the development
  report logs it and passes the body on uninspected. Set it to the memory
  the process can spend on bodies under inspection, with `[server]
  request_body_timeout_seconds` (off by default; `cargo rullst doctor` warns
  when the bound is set without it); `SecurityConfig::validate` accepts 1 MiB
  to 1 TiB.
- The WAF joins a request body's frames into one buffer as they arrive,
  with or without `waf_max_body_bytes_in_flight`, instead of keeping every
  frame until the body ends: a body sent in many small pieces now holds at
  most about twice its own size while it is read, and its own size once
  read.
