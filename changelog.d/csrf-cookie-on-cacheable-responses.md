### Security

- With `[app] behavior = "13.1"`, the `rullst_csrf` cookie that a first `GET`
  or `HEAD` mints is no longer set on any response that a shared cache may
  store under RFC 9111: one whose `Cache-Control` has neither `no-store` nor
  a `private` covering `Set-Cookie`, such as `max-age=300` or `no-cache`
  alone. 13.0.0 withheld it only from a `public` or `s-maxage` response, so a
  cache that stores `Set-Cookie` could serve one visitor's token to others.
  A response without `Cache-Control` still gets the cookie, because the
  secure headers label it `no-store`. A page that renders a form for a
  first-time visitor keeps `no-store` or sets `private`. The default
  `behavior = "13.0"` is unchanged; `cargo rullst upgrade` lists the change
  among the opt-in items, and new projects' `Rullst.toml` names it.
