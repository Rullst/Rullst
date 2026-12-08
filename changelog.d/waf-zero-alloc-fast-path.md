### Changed

- `rullst-core`: eliminated per-request heap allocations on the Core WAF inspection fast path for plain-ASCII cookies, query strings, and `Referer` headers without whitespace runs or SQL comments, and pre-sized access-log line buffers in `Server`.
