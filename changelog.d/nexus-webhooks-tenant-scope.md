### Changed

- Nexus webhooks panel: `Nexus::with_tenant_webhook_outbox(name, tenant_id,
  outbox)` registers the outbox of one tenant, which `/nexus/webhooks` shows
  and retries only for a request whose trusted `TenantContext` names exactly
  that tenant; any other request gets `404` on its retry, as for an unknown
  outbox. An outbox registered with `with_webhook_outbox` is now shown and
  retried only for requests without a `TenantContext` (13.1.0-rc.1 showed
  every outbox to every administrator the access policy admitted). An
  invalid tenant identifier makes `try_build` fail with
  `NexusBuildError::InvalidWebhookOutbox`, and a required audit row of a
  retry records the outbox's tenant.
