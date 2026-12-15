### Fixed

- `rullst-mail` documentation: `MAIL_DRIVER=memory` does not build a fresh
  store per message. Each message goes into the process-wide `MailTrap` store
  that tests inspect, which keeps every message until `MailTrap::clear()`; the
  README and the book now say so.
