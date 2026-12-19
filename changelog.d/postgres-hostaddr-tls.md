### Changed

- The PostgreSQL stores that force `sslmode=verify-full` for a remote server
  (the mail suppression list, recurring message schedules, the privacy
  consent and age-assurance stores, the shared passkey ceremony store and the
  account recovery store) now judge the address SQLx connects to: a
  `hostaddr` in the URL, else the `PGHOSTADDR` environment variable, and only
  without either the host name. SQLx 0.9.1 connects to `hostaddr` and keeps
  the host name for TLS only, so a URL such as
  `postgres://localhost/db?hostaddr=192.0.2.10` reaches a remote server and is
  now verified, while a loopback `hostaddr` (a tunnel) keeps the requested
  mode. With `PGHOSTADDR` set to a remote address, the server's certificate
  must match the URL's host name.
