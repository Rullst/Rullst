mod access;
pub mod ai_chat;
mod assets;
pub mod audit;
pub mod crud;
mod instant;
mod metadata;
mod principal;
pub mod security;
mod stylesheet;
pub mod telemetry;
mod time_zone;
pub mod types;
pub mod ui;
mod webhooks;

pub use access::*;
pub use ai_chat::*;
pub use audit::*;
pub use crud::*;
pub use principal::*;
pub use security::*;
pub use telemetry::*;
pub use time_zone::*;
pub use types::*;
pub use ui::*;

use axum::{
    Router as AxumRouter,
    routing::{delete, get, post, put},
};
use std::sync::Arc;

/// The main entry point for configuring and mounting the Rullst Nexus Panel.
pub struct Nexus {
    registry: Vec<RegistryEntry>,
    brand: String,
    auth: Option<PendingAuthPolicy>,
    audit_policy: NexusAuditPolicy,
    time_zone: NexusTimeZone,
    stylesheets: Vec<String>,
    #[cfg(feature = "webhooks")]
    webhook_outboxes: Vec<(
        String,
        Option<String>,
        rullst_messaging::webhooks::WebhookOutbox,
    )>,
}

enum PendingAuthPolicy {
    Validated(NexusAuthPolicy),
    Basic { username: String, password: String },
}

impl Default for Nexus {
    fn default() -> Self {
        Self::new()
    }
}

impl Nexus {
    pub fn new() -> Self {
        Self {
            registry: Vec::new(),
            brand: "Rullst App".to_string(),
            auth: None,
            audit_policy: NexusAuditPolicy::Disabled,
            time_zone: NexusTimeZone::utc(),
            stylesheets: Vec::new(),
            #[cfg(feature = "webhooks")]
            webhook_outboxes: Vec::new(),
        }
    }

    pub fn register<M: NexusModel>(mut self) -> Self {
        let pk_columns = M::nexus_pk_columns();
        self.registry.push(RegistryEntry {
            table: M::nexus_table(),
            label: M::nexus_label(),
            icon: M::nexus_icon(),
            pk: pk_columns.first().copied().unwrap_or_else(M::nexus_pk),
            pk_columns,
            tenant_column: M::nexus_tenant_column(),
            fields: M::nexus_fields(),
        });
        self
    }

    pub fn with_brand(mut self, brand: impl Into<String>) -> Self {
        self.brand = brand.into();
        self
    }

    pub fn with_auth(mut self, username: impl Into<String>, password: impl Into<String>) -> Self {
        self.auth = Some(PendingAuthPolicy::Basic {
            username: username.into(),
            password: password.into(),
        });
        self
    }

    /// Selects a validated access policy for the Nexus admin panel.
    pub fn with_auth_policy(mut self, policy: NexusAuthPolicy) -> Self {
        self.auth = Some(PendingAuthPolicy::Validated(policy));
        self
    }

    /// Requires every successful create, update, delete, or batch mutation to
    /// append a minimized record to `rullst_nexus_audits` atomically.
    ///
    /// Applications must install the fixed schema during deployment with
    /// [`create_nexus_audit_table`]. A missing or unavailable audit table makes
    /// mutations fail closed without committing their data changes.
    pub fn with_required_audit(mut self) -> Self {
        self.audit_policy = NexusAuditPolicy::Required;
        self
    }

    /// [`Self::with_required_audit`], and a batch delete or deactivation
    /// writes one audit row for each record it matched, with the record's key
    /// and a count of 1, so the trail names what a batch removed. A record
    /// that was already inactive is matched too. The rows share the batch's
    /// action and correlation ID.
    ///
    /// The key is stored as submitted. A batch is refused when the audit
    /// cannot hold one of its keys: longer than 256 bytes, with a space at
    /// either end, or with a control character. The keys stay in the audit
    /// table after a deletion, personal data in a key included.
    ///
    /// Without it a batch writes one row with the count and no key. With it
    /// Nexus sends two statements for each selected record (at most 1,000
    /// records) in the batch's transaction. Added in 13.1.0-rc.2.
    pub fn with_required_record_audit(mut self) -> Self {
        self.audit_policy = NexusAuditPolicy::RequiredPerRecord;
        self
    }

    /// Shows and reads `DateTimeUtc` form values as wall times in `zone`
    /// (UTC by default) and names the zone next to those fields. Added in
    /// v13; see [`NexusTimeZone`].
    pub fn with_time_zone(mut self, zone: NexusTimeZone) -> Self {
        self.time_zone = zone;
        self
    }

    /// Links an application stylesheet on every Nexus page, after Nexus's own
    /// `/nexus/assets/nexus.css`, so its rules override the panel's at equal
    /// specificity: for example
    /// `.with_stylesheet("/static/nexus-overrides.css")` with
    /// `.nexus-table-wrap { overflow-x: auto; }`. Call it again to add another
    /// stylesheet (at most eight, linked in the order added).
    ///
    /// `path` must be served by the application itself, so the production
    /// CSP (`style-src 'self'`) admits it: a path starting with a single `/`,
    /// at most 512 visible ASCII characters without quotes, `<`, `>`, `` ` ``
    /// or `\`; a query string such as `?v=3` is kept. [`Nexus::try_build`]
    /// fails with [`NexusBuildError::InvalidStylesheet`] otherwise. The
    /// application serves the file (and decides who may read it); Nexus only
    /// links it. Added in 13.0.0-alpha.5.
    pub fn with_stylesheet(mut self, path: impl Into<String>) -> Self {
        self.stylesheets.push(path.into());
        self
    }

    /// Explicitly enables loopback-only access for debug builds.
    pub fn with_local_access(self, access: LocalNexusAccess) -> Self {
        self.with_auth_policy(NexusAuthPolicy::loopback_only(access))
    }

    /// Registers an outgoing [`rullst_messaging::webhooks::WebhookOutbox`] for
    /// delivery-status monitoring and one-click dead-letter retry under
    /// `/nexus/webhooks` (feature `webhooks`, facade `nexus-webhooks`).
    ///
    /// `name` must be 1 to 64 lowercase ASCII letters, digits, `-` or `_`,
    /// starting with a letter or digit, and unique across registered outboxes
    /// (at most 16). Nexus renders minimized delivery metadata only and never
    /// displays payload bytes, destination URLs, or signing credentials.
    ///
    /// An outbox registered here belongs to no tenant: only a request
    /// without tenant machinery (neither a
    /// [`TenantContext`](rullst_core::security::TenantContext) nor a
    /// [`TenantMembership`](rullst_core::security::TenantMembership)) sees it
    /// and may retry its dead letters. A request with a membership but no
    /// selected tenant sees no outbox at all. Register a tenant's outbox with
    /// [`Self::with_tenant_webhook_outbox`]. Added in 13.1.0.
    #[cfg(feature = "webhooks")]
    pub fn with_webhook_outbox(
        mut self,
        name: impl Into<String>,
        outbox: rullst_messaging::webhooks::WebhookOutbox,
    ) -> Self {
        self.webhook_outboxes.push((name.into(), None, outbox));
        self
    }

    /// Registers the outgoing webhook outbox holding one tenant's deliveries,
    /// like [`Self::with_webhook_outbox`] (the same name rules and limit of
    /// 16 outboxes in all).
    ///
    /// Only a request whose trusted
    /// [`TenantContext`](rullst_core::security::TenantContext) names exactly
    /// `tenant_id` sees the outbox in `/nexus/webhooks` and may retry its dead
    /// letters; any other request is answered as if the outbox did not
    /// exist (`404` on retry). `tenant_id` follows the `TenantContext` rules
    /// (1 to 128 ASCII letters, digits, `-`, `_`, `.` or `:`), otherwise
    /// [`Self::try_build`] fails with
    /// [`NexusBuildError::InvalidWebhookOutbox`]. A required audit row of a
    /// retry records the tenant. Added in 13.1.0.
    #[cfg(feature = "webhooks")]
    pub fn with_tenant_webhook_outbox(
        mut self,
        name: impl Into<String>,
        tenant_id: impl Into<String>,
        outbox: rullst_messaging::webhooks::WebhookOutbox,
    ) -> Self {
        self.webhook_outboxes
            .push((name.into(), Some(tenant_id.into()), outbox));
        self
    }

    /// Builds the Nexus router only after validating an explicit access policy.
    ///
    /// Without the `ai` feature, `/chat` and `/chat/query` answer 404 with a
    /// notice naming the feature, and the panel shows no assistant link.
    pub fn try_build(self) -> Result<AxumRouter, NexusBuildError> {
        let policy = match self.auth {
            Some(PendingAuthPolicy::Validated(policy)) => validate_policy(policy)?,
            Some(PendingAuthPolicy::Basic { username, password }) => {
                NexusAuthPolicy::basic(username, password)?
            }
            None => return Err(NexusBuildError::MissingAuthenticationPolicy),
        };
        metadata::validate_registry(&self.registry)?;
        stylesheet::validate(&self.stylesheets)?;
        #[cfg(feature = "webhooks")]
        let webhook_registry = webhooks::WebhookRegistry::try_new(self.webhook_outboxes)?;

        let state = Arc::new(NexusState {
            registry: Arc::new(self.registry),
            brand: Arc::new(self.brand),
            audit_policy: self.audit_policy,
        });

        let router = AxumRouter::new()
            .route("/", get(nexus_dashboard))
            // rullst-access: admin — protected by policy.protect_router below.
            .route("/table/{table}", get(nexus_table_view))
            // rullst-access: admin — protected by policy.protect_router below.
            .route("/table/{table}/search", get(nexus_table_search))
            // rullst-access: admin — protected by policy.protect_router below.
            .route("/table/{table}/new", get(nexus_new_form))
            // rullst-access: admin — protected by policy.protect_router below.
            .route("/table/{table}", post(nexus_create_record))
            // rullst-access: admin — protected by policy.protect_router below.
            .route("/table/{table}/{id}/edit", get(nexus_edit_form))
            .route(
                // rullst-access: admin — protected by policy.protect_router below.
                "/table/{table}/{id}",
                put(nexus_update_record).post(nexus_update_record),
            )
            // rullst-access: admin — protected by policy.protect_router below.
            .route("/table/{table}/{id}", delete(nexus_delete_record))
            // rullst-access: admin — protected by policy.protect_router below.
            .route("/table/{table}/batch", post(nexus_batch_action))
            // Record routes under a distinct `record` segment: a key such as
            // `new`, `search` or `batch` cannot collide with an action route.
            // rullst-access: admin — protected by policy.protect_router below.
            .route("/table/{table}/record/{id}/edit", get(nexus_edit_form))
            .route(
                // rullst-access: admin — protected by policy.protect_router below.
                "/table/{table}/record/{id}",
                put(nexus_update_record)
                    .post(nexus_update_record)
                    .delete(nexus_delete_record),
            )
            .merge(chat_routes())
            .merge(webhook_routes(
                #[cfg(feature = "webhooks")]
                webhook_registry,
            ))
            .route("/security", get(nexus_security_page))
            .route("/telemetry", get(nexus_telemetry_page))
            // rullst-access: admin — same-origin shell assets behind the same policy.
            .merge(assets::router())
            .layer(axum::middleware::from_fn(
                rullst_core::security::csrf_middleware,
            ))
            .layer(axum::Extension(self.time_zone))
            .layer(axum::middleware::from_fn(crud::provide_masking));
        let router = if self.stylesheets.is_empty() {
            router
        } else {
            router.layer(axum::middleware::from_fn_with_state(
                Arc::<[String]>::from(self.stylesheets),
                stylesheet::scope,
            ))
        };

        let router = policy.protect_router(router)?;

        Ok(router.with_state(state))
    }
}

/// The assistant's routes: the AI assistant with the `ai` feature, otherwise
/// a 404 notice that names the feature, on the same paths.
fn chat_routes() -> AxumRouter<Arc<NexusState>> {
    #[cfg(feature = "ai")]
    {
        AxumRouter::new()
            .route("/chat", get(nexus_chat_page))
            .route("/chat/query", post(nexus_chat_query))
    }
    #[cfg(not(feature = "ai"))]
    {
        AxumRouter::new()
            .route("/chat", get(ai_chat::disabled::page))
            .route("/chat/query", post(ai_chat::disabled::query))
    }
}

/// The outgoing webhooks routes: delivery status and retry with the `webhooks`
/// feature, otherwise a 404 notice naming the feature on the same paths.
fn webhook_routes(
    #[cfg(feature = "webhooks")] registry: webhooks::WebhookRegistry,
) -> AxumRouter<Arc<NexusState>> {
    webhooks::routes(
        #[cfg(feature = "webhooks")]
        registry,
    )
}

#[cfg(test)]
#[path = "builder_tests.rs"]
mod tests;
