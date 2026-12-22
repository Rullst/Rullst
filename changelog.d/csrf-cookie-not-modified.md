### Security

- The CSRF middleware no longer sets the `rullst_csrf` cookie on a `304 Not Modified` response, under either `[app] behavior`: a `304` has no body to carry a form, and a cache revalidating a stored response copies the `304`'s header fields into it. A visitor without the cookie gets it from the next answer that is neither a `304` nor one a shared cache may store. When the middleware withholds the cookie (for a `304` or a response that a shared cache may store), it logs the path and status at `debug` level.
