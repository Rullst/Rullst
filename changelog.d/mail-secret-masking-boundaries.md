### Fixed

- `rullst-mail`: the mandatory secret masking rewrote ordinary text and links
  and reported success: `the bearer of this card` became `the bearer
  [REDACTED] this card`, and a link parameter whose name only ended in `key`,
  `token`, `secret` or `password` (`?sortkey=price`, `?reset_password=1`,
  `hotkey=F5`) lost its value. A `password=`, `secret=`, `api_key=`, `key=` or
  `token=` value is still masked whatever it is when the name starts there
  (for example `?key=` or `&token=`); when the marker only ends a longer name
  (`sortkey=`, `client_secret=`), the value is masked only when it looks like
  a token (16 or more base64url or JWT characters that are not a plain word).
  After `bearer `, such a value or any value of an `Authorization:` header is
  masked. The same rule decides when an attachment is refused with
  `secret_detected` and when an `ActionLink` is refused for carrying a
  credential.
