### Added

- `rullst-security`: `LoginGuard::try_begin_attempt` (and the same method on
  `RedisLoginGuard`) counts a login attempt before its password is verified
  and returns the new `LoginAttempt`: `Admitted { failure_delay }` or
  `Jailed { remaining }`. With the older order (`is_jailed`, verify,
  `record_login_failure`) an attempt was counted only after it failed, so
  every attempt of a parallel burst that passed the jail check was verified:
  50 simultaneous guesses on one account were all checked with
  `max_failures = 5`. With `try_begin_attempt` at most `max_failures`
  attempts on one identity are verified per jail period. On a failed
  verification wait `failure_delay` and do not also call
  `record_login_failure`; on success call `record_login_success`. The older
  methods are unchanged.
- `rullst-security`: `SriError::NotRegularFile`, returned by
  `sri_script_tag_from_file` and `sri_link_tag_from_file` for a path that is a
  directory, a device, a pipe or a socket.
