//! Outgoing webhooks delivery status panel and one-click dead-letter retry.

pub(crate) mod disabled;
#[cfg(feature = "webhooks")]
mod handlers;
#[cfg(feature = "webhooks")]
mod retry;
#[cfg(feature = "webhooks")]
mod views;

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
    pub(crate) outbox: rullst_messaging::webhooks::WebhookOutbox,
}

#[cfg(feature = "webhooks")]
#[derive(Clone, Default)]
pub(crate) struct WebhookRegistry {
    outboxes: Arc<[RegisteredWebhookOutbox]>,
}

#[cfg(feature = "webhooks")]
impl WebhookRegistry {
    pub(crate) fn try_new(
        entries: Vec<(String, rullst_messaging::webhooks::WebhookOutbox)>,
    ) -> Result<Self, crate::nexus::NexusBuildError> {
        if entries.len() > MAX_WEBHOOK_OUTBOXES {
            return Err(crate::nexus::NexusBuildError::InvalidWebhookOutbox);
        }
        let mut seen = std::collections::HashSet::with_capacity(entries.len());
        let mut registered = Vec::with_capacity(entries.len());
        for (name, outbox) in entries {
            if !validate_outbox_name(&name) || !seen.insert(name.clone()) {
                return Err(crate::nexus::NexusBuildError::InvalidWebhookOutbox);
            }
            registered.push(RegisteredWebhookOutbox { name, outbox });
        }
        Ok(Self {
            outboxes: Arc::from(registered),
        })
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &RegisteredWebhookOutbox> {
        self.outboxes.iter()
    }

    pub(crate) fn len(&self) -> usize {
        self.outboxes.len()
    }

    pub(crate) fn get(&self, name: &str) -> Option<&RegisteredWebhookOutbox> {
        self.outboxes.iter().find(|entry| entry.name == name)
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
