### Changed

- `rullst-mail`: `AwsSesDriver` (offline fixture) and `SmtpDriver` (offline mock) now execute the same pre-send message checks as live delivery (verified sender, future-delivery guard, body presence, attachment MIME/limits, and 7-bit SES addresses) before recording to `OfflineMailMock` (`#843`).
