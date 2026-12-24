### Changed

- **Core WAF with `behavior = "13.1"`: a text with a `%` that decodes nothing
  is read once.** The second percent-decoding pass read the same text again,
  which took twice the time and twice the steps of its budget.
