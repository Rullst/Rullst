### Added
- `rullst-messaging`: add metadata-only `WebhookOutbox::namespace`, `WebhookOutbox::delivery_summary`, and `WebhookOutbox::recent_deliveries` (`WebhookDeliveryState`, `WebhookDeliverySummary`, `WebhookDeliveryRecord`) without exposing payload bytes, destination URLs, or signing keys.
- `rullst-nexus` / `rullst`: add the optional `webhooks` (`nexus-webhooks` facade) feature, `Nexus::with_webhook_outbox`, and `/nexus/webhooks` delivery status and CSRF-protected one-click dead-letter retry panel (returning 404 with a feature notice when disabled).
  Under `Nexus::with_required_audit()` a retry writes its `webhook_retry`
  audit row before the retry and commits it once the retry is queued: when
  the row cannot be written the panel answers `503` and the delivery stays
  dead, and a retry the outbox refuses rolls the row back. The retry and the
  commit run in a task of their own, so a client that disconnects does not
  stop them in between; when the outbox times out, the delivery's state
  decides: found queued, the row commits and the panel reports it queued.
