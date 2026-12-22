### Fixed

- `rullst-mail`'s `LocalAttachmentInspector` no longer scans large attachments
  on the async runtime's worker thread. An attachment of 64 KiB or more is
  copied and scanned on a thread of its own, at most one per CPU at a time, so
  up to 25 MiB of attachments in one message no longer hold up other requests.
  Verdicts are unchanged.
