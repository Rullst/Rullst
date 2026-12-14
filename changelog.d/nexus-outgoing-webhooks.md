### Added
- `rullst-messaging`: add metadata-only `WebhookOutbox::namespace`, `WebhookOutbox::delivery_summary`, and `WebhookOutbox::recent_deliveries` (`WebhookDeliveryState`, `WebhookDeliverySummary`, `WebhookDeliveryRecord`) without exposing payload bytes, destination URLs, or signing keys.
- `rullst-nexus` / `rullst`: add the optional `webhooks` (`nexus-webhooks` facade) feature, `Nexus::with_webhook_outbox`, and `/nexus/webhooks` delivery status and CSRF-protected one-click dead-letter retry panel (returning 404 with a feature notice when disabled).
