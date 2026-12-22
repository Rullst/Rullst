### Fixed

- The Nexus webhooks panel showed a Retry button for a dead letter whose
  delivery window had ended, and the outbox then refused the retry with
  `409`. The button is now shown only while the new
  `WebhookOutbox::can_retry` (`rullst-messaging`) says the outbox would
  accept the retry: a dead letter, not cancelled, before the end of its
  window by the outbox's clock. The dead-letter count, which includes those
  past their window, now says "Retry within the delivery window".
