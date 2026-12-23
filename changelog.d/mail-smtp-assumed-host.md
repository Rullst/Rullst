### Fixed

- The `Mail` facade logs a warning when it builds the SMTP driver in staging or
  production without `MAIL_HOST`. The driver still uses `127.0.0.1`, as before,
  but a deployment that lost the setting no longer sees only failed sends. An
  invalid `RULLST_ENV` is named in the warning and does not stop the send.
