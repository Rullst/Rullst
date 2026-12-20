### Security

- The PostgreSQL stores that force `sslmode=verify-full` for a remote server
  (the mail suppression list, recurring message schedules, the privacy
  consent and age-assurance stores, the shared passkey ceremony store and the
  account recovery store) decided whether the server is local from the host
  name alone. SQLx 0.9.1 connects to `hostaddr` (from the URL, else the
  `PGHOSTADDR` environment variable) and keeps the host name for TLS only.
  With a Rullst version before this one and a lockfile that resolves SQLx
  0.9.1, a store whose host is local (`localhost`, a loopback address) while
  `hostaddr` or `PGHOSTADDR` names a remote address connected to that address
  in the `sslmode` the URL requested, `disable` included, instead of
  `verify-full`. That combination comes from the deployment's own
  configuration, not from request input, and SQLx 0.9.0 was not affected (it
  used a URL `hostaddr` as the host). The stores now judge the address SQLx
  connects to: a `hostaddr` in the URL, else `PGHOSTADDR`, and only without
  either the host name; a Unix socket stays local. A URL such as
  `postgres://localhost/db?hostaddr=192.0.2.10` is verified, while a loopback
  `hostaddr` (a tunnel) keeps the requested mode. With `PGHOSTADDR` set to a
  remote address, the server's certificate must match the URL's host name.
