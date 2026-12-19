//! Outgoing webhooks delivery status panel and one-click dead-letter retry.

pub(crate) mod disabled;
#[cfg(feature = "webhooks")]
mod handlers;
#[cfg(feature = "webhooks")]
mod retry;
#[cfg(feature = "webhooks")]
mod views;

#[cfg(all(test, feature = "webhooks"))]
mod tenant_tests;
#[cfg(test)]
mod tests;

use axum::{
    Router as AxumRouter,
    routing::{get, post},
};
use std::sync::Arc;

use crate::nexus::types::NexusState;

/// Whether this build includes the outgoing webhooks panel (`webhooks` feature).
pub(crate) const WEBHOOKS_ENABLED: bool = cfg!(feature = "webhooks");

/// Maximum number of outgoing webhook outboxes that one Nexus instance may mount.
#[cfg(feature = "webhooks")]
pub(crate) const MAX_WEBHOOK_OUTBOXES: usize = 16;

/// Maximum byte length of a registered outbox slug.
#[cfg(any(feature = "webhooks", test))]
const MAX_OUTBOX_NAME_BYTES: usize = 64;

/// Validates an outbox slug registered via `Nexus::with_webhook_outbox`.
#[cfg(any(feature = "webhooks", test))]
pub(crate) fn validate_outbox_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    let Some(&first) = bytes.first() else {
        return false;
    };
    bytes.len() <= MAX_OUTBOX_NAME_BYTES
        && (first.is_ascii_lowercase() || first.is_ascii_digit())
        && bytes.iter().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'_')
        })
}

#[cfg(feature = "webhooks")]
pub(crate) struct RegisteredWebhookOutbox {
    pub(crate) name: String,
    /// The tenant whose deliveries the outbox holds; `None` for an outbox
    /// registered without one.
    pub(crate) tenant: Option<String>,
    pub(crate) outbox: rullst_messaging::webhooks::WebhookOutbox,
}

#[cfg(feature = "webhooks")]
impl RegisteredWebhookOutbox {
    /// Whether a request with this trusted tenant (`None` without a
    /// `TenantContext`) may see and act on the outbox: only an exact match,
    /// so a tenant never sees another tenant's outbox or an outbox registered
    /// without a tenant, and a request without a tenant sees only those.
    pub(crate) fn visible_to(&self, tenant: Option<&str>) -> bool {
        self.tenant.as_deref() == tenant
    }
}

#[cfg(feature = "webhooks")]
#[derive(Clone, Default)]
pub(crate) struct WebhookRegistry {
    outboxes: Arc<[RegisteredWebhookOutbox]>,
}

#[cfg(feature = "webhooks")]
impl WebhookRegistry {
    pub(crate) fn try_new(
        entries: Vec<(
            String,
            Option<String>,
            rullst_messaging::webhooks::WebhookOutbox,
        )>,
    ) -> Result<Self, crate::nexus::NexusBuildError> {
        if entries.len() > MAX_WEBHOOK_OUTBOXES {
            return Err(crate::nexus::NexusBuildError::InvalidWebhookOutbox);
        }
        let mut seen = std::collections::HashSet::with_capacity(entries.len());
        let mut registered = Vec::with_capacity(entries.len());
        for (name, tenant, outbox) in entries {
            let valid_tenant = tenant.as_ref().is_none_or(|tenant| {
                rullst_core::security::TenantContext::try_new(tenant.as_str()).is_ok()
            });
            if !valid_tenant || !validate_outbox_name(&name) || !seen.insert(name.clone()) {
                return Err(crate::nexus::NexusBuildError::InvalidWebhookOutbox);
            }
            registered.push(RegisteredWebhookOutbox {
                name,
                tenant,
                outbox,
            });
        }
        Ok(Self {
            outboxes: Arc::from(registered),
        })
    }

    /// The outboxes a request with this tenant may see, in registration order.
    pub(crate) fn visible<'a>(
        &'a self,
        tenant: Option<&'a str>,
    ) -> impl Iterator<Item = &'a RegisteredWebhookOutbox> {
        self.outboxes
            .iter()
            .filter(move |entry| entry.visible_to(tenant))
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.outboxes.len()
    }

    /// The named outbox when a request with this tenant may act on it;
    /// another tenant's outbox is reported as unknown.
    pub(crate) fn get(&self, name: &str, tenant: Option<&str>) -> Option<&RegisteredWebhookOutbox> {
        self.outboxes
            .iter()
            .find(|entry| entry.name == name && entry.visible_to(tenant))
    }
}

/// Mounts the `/webhooks` routes with the `webhooks` feature, or a 404 notice
/// naming the feature otherwise.
pub(crate) fn routes(
    #[cfg(feature = "webhooks")] registry: WebhookRegistry,
) -> AxumRouter<Arc<NexusState>> {
    #[cfg(feature = "webhooks")]
    {
        AxumRouter::new()
            .route("/webhooks", get(handlers::nexus_webhooks_page))
            .route(
                // rullst-access: admin — protected by policy.protect_router in Nexus::try_build.
                "/webhooks/{name}/retry",
                post(handlers::nexus_webhook_retry),
            )
            .layer(axum::Extension(registry))
    }
    #[cfg(not(feature = "webhooks"))]
    {
        AxumRouter::new()
            .route("/webhooks", get(disabled::page))
            // rullst-access: admin — protected by policy.protect_router in Nexus::try_build.
            .route("/webhooks/{name}/retry", post(disabled::retry))
    }
}
