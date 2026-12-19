### Fixed

- `V13-SIGNED-WEBHOOK-WAF-BODY` treated every quoted path in a Rust file
  containing the text `signed_webhook` as registered, so a comment such as
  `// listed in [security] csrf_signed_webhook_paths` silenced the finding.
  A path now counts as registered only when it is an argument of a real
  `signed_webhook(..)` call (outside comments and strings), as a string
  literal or a name that a `const` or `let` binds to that literal ([#1019](https://github.com/Rullst/Rullst/issues/1019)).
