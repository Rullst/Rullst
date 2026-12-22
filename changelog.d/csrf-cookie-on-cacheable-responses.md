### Security

- With `[app] behavior = "13.1"`, the `rullst_csrf` cookie that a first `GET`
  or `HEAD` mints is set only on a response whose `Cache-Control` has
  `no-store` or a `private` covering `Set-Cookie` (RFC 9111 section 3), and
  no longer on one with `max-age=300` or `no-cache` alone. A response
  without `Cache-Control` still gets the cookie, because the secure headers
  label it `no-store`. A page that renders a form keeps `no-store` or sets
  `private`, or a first-time visitor's form is refused with `403`. The
  default `behavior = "13.0"` is unchanged; `cargo rullst upgrade` lists the
  change among the opt-in items, and new projects' `Rullst.toml` names it.
  Under either behavior, send `private` or `no-store` on every page that
  renders a form or a `CsrfToken`.
