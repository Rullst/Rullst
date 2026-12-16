### Changed

- `rullst-mail`: `AwsSesDriver` (offline fixture) and `SmtpDriver` (offline mock) now execute the same pre-send message checks as live delivery (verified sender, future-delivery guard, body presence, attachment MIME/limits, and 7-bit SES addresses) before recording to `OfflineMailMock` (`#843`).
  Tests or development flows that sent a message without a sender or body
  through the SMTP or SES mock now get the error production would have
  returned (`MailError::ConfigError` or `ValidationError` instead of `Ok(())`);
  set `MAIL_FROM` (or `[mail] from`) or the message's `from`, and a body.
