### Fixed

- `rullst-studio` (`/studio/sql`, new in 13.1, never released): a statement of
  several lines drafted there, as an AI client usually writes it, could never
  be approved from a browser: the approval token was signed over LF line
  endings and the browser posts the hidden form field with CRLF, so the answer
  was always "Invalid or expired SQL approval token". `validate_read_only_sql`
  now returns the statement with LF line endings, and the token is signed and
  verified over that form.
