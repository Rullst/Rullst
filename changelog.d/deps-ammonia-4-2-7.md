### Changed

- `rullst-security` and `rullst-nexus` require `ammonia` 4.2.7 or later
  (`RUSTSEC-2026-0716`). `HtmlSanitizer` and the Nexus chat were not affected:
  the defect needs the `math` and `set` tags, and neither allowlist has them.
  In an existing application, `cargo update -p ammonia` applies it.
