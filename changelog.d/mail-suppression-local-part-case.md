### Added

- `rullst-mail`: `CaseInsensitiveSuppressionStore` wraps any suppression store
  so that a bounce or complaint for `alice@example.com` also blocks
  `Alice@example.com`, and the reverse. It is opt-in because suppression has
  compared the local part exactly since 13.0; existing entries stay valid.
