//! HTTP handlers for `/nexus/webhooks` and `/nexus/webhooks/{name}/retry`.

use axum::{
    Extension, Form,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::Html,
};
use rullst_core::security::{CsrfToken, TenantContext, TenantMembership};
use rullst_messaging::webhooks::WebhookError;
use serde::Deserialize;
use std::sync::Arc;

use super::retry::{RetryOutcome, spawn_retry};
use super::views::{OutboxSnapshot, RetryFeedback, render_webhooks_page};
use super::{TenantScope, WebhookRegistry};
use crate::nexus::{
    NexusAuditPolicy, NexusPrincipal,
    audit::{MutationAudit, append_mutation, auditable_record_key, correlation_id},
    types::NexusState,
};

const MAX_RECENT_DELIVERIES: usize = 50;
const MAX_DELIVERY_ID_BYTES: usize = 128;

#[derive(Deserialize)]
pub(crate) struct RetryWebhookForm {
    pub(crate) delivery_id: String,
    #[serde(default, rename = "_token")]
    pub(crate) _token: Option<String>,
}

pub(crate) fn valid_delivery_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_DELIVERY_ID_BYTES
        && id
            .bytes()
            .all(|byte| !byte.is_ascii_control() && !byte.is_ascii_whitespace())
}

pub(crate) fn retry_error_response(error: &WebhookError) -> (StatusCode, &'static str) {
    match error {
        WebhookError::InvalidInput(_) => (StatusCode::BAD_REQUEST, "Invalid delivery identifier."),
        WebhookError::InvalidLease => (
            StatusCode::CONFLICT,
            "Delivery cannot be retried (not dead-lettered, already cancelled, or past its delivery window).",
        ),
        WebhookError::Timeout => (
            StatusCode::GATEWAY_TIMEOUT,
            "Outbox storage timed out while queuing the retry; check the delivery's state before trying again.",
        ),
        _ => (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not re-queue the delivery; check outbox storage health.",
        ),
    }
}

/// The snapshots of the outboxes a request with this tenant may see. A
/// record's Retry is offered only while the outbox would accept it.
async fn collect_snapshots(
    registry: &WebhookRegistry,
    tenant: TenantScope<'_>,
) -> Vec<OutboxSnapshot> {
    let mut snapshots = Vec::new();
    for entry in registry.visible(tenant) {
        let state = match (
            entry.outbox.delivery_summary().await,
            entry.outbox.recent_deliveries(MAX_RECENT_DELIVERIES).await,
        ) {
            (Ok(summary), Ok(records)) => Ok((
                summary,
                records
                    .into_iter()
                    .map(|record| {
                        let retryable = entry.outbox.can_retry(&record);
                        (record, retryable)
                    })
                    .collect(),
            )),
            _ => Err("Outbox storage is currently unavailable."),
        };
        snapshots.push(OutboxSnapshot {
            name: entry.name.clone(),
            namespace: entry.outbox.namespace().to_string(),
            state,
        });
    }
    snapshots
}

/// `GET /nexus/webhooks` — renders live delivery counts and recent records
/// of the outboxes the request's tenant may see.
pub(crate) async fn nexus_webhooks_page(
    State(state): State<Arc<NexusState>>,
    Extension(registry): Extension<WebhookRegistry>,
    tenant: Option<Extension<TenantContext>>,
    membership: Option<Extension<TenantMembership>>,
    csrf: Option<Extension<CsrfToken>>,
    headers: HeaderMap,
) -> Html<String> {
    let tenant = TenantScope::of(
        tenant.as_ref().map(|context| &context.0),
        membership.is_some(),
    );
    let snapshots = collect_snapshots(&registry, tenant).await;
    let html = render_webhooks_page(
        &state,
        &headers,
        &snapshots,
        csrf.as_ref().map(|token| token.0.as_str()),
        None,
    );
    Html(html)
}

/// `POST /nexus/webhooks/{name}/retry` — re-queues one dead-lettered delivery
/// of an outbox the request's tenant may see; any other outbox is unknown.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn nexus_webhook_retry(
    State(state): State<Arc<NexusState>>,
    Extension(registry): Extension<WebhookRegistry>,
    Path(name): Path<String>,
    principal: Option<Extension<NexusPrincipal>>,
    tenant: Option<Extension<TenantContext>>,
    membership: Option<Extension<TenantMembership>>,
    csrf: Option<Extension<CsrfToken>>,
    headers: HeaderMap,
    Form(form): Form<RetryWebhookForm>,
) -> (StatusCode, Html<String>) {
    let csrf_str = csrf.as_ref().map(|token| token.0.as_str());
    let tenant = TenantScope::of(
        tenant.as_ref().map(|context| &context.0),
        membership.is_some(),
    );

    let Some(entry) = registry.get(&name, tenant) else {
        let snapshots = collect_snapshots(&registry, tenant).await;
        let feedback = RetryFeedback::Err("Unknown webhook outbox.".to_string());
        let html = render_webhooks_page(&state, &headers, &snapshots, csrf_str, Some(&feedback));
        return (StatusCode::NOT_FOUND, Html(html));
    };

    let delivery_id = form.delivery_id.trim();
    if !valid_delivery_id(delivery_id) {
        let snapshots = collect_snapshots(&registry, tenant).await;
        let feedback = RetryFeedback::Err("Invalid delivery identifier.".to_string());
        let html = render_webhooks_page(&state, &headers, &snapshots, csrf_str, Some(&feedback));
        return (StatusCode::BAD_REQUEST, Html(html));
    }

    let corr = correlation_id(&headers);
    // Under required audit the row is written first, in a transaction that
    // commits only if the retry is queued: the outbox is another database,
    // so the two cannot commit atomically. Both steps run in a task the
    // request does not own (`spawn_retry`), and a timeout after which the
    // delivery is found queued is audited as queued.
    let audit = if state.audit_policy == NexusAuditPolicy::Required {
        let Some(Extension(ref actor)) = principal else {
            let snapshots = collect_snapshots(&registry, tenant).await;
            let feedback =
                RetryFeedback::Err("Authenticated Nexus principal required for audit.".to_string());
            let html =
                render_webhooks_page(&state, &headers, &snapshots, csrf_str, Some(&feedback));
            return (StatusCode::FORBIDDEN, Html(html));
        };
        let audited = RetryAudit {
            delivery_id,
            tenant_id: entry.tenant.as_deref(),
            correlation: corr.as_deref(),
        };
        match begin_retry_audit(actor, &audited).await {
            Ok(transaction) => Some(transaction),
            Err(_) => {
                let snapshots = collect_snapshots(&registry, tenant).await;
                let feedback = RetryFeedback::Err(
                    "Required Nexus audit could not be recorded; retry was not queued.".to_string(),
                );
                let html =
                    render_webhooks_page(&state, &headers, &snapshots, csrf_str, Some(&feedback));
                return (StatusCode::SERVICE_UNAVAILABLE, Html(html));
            }
        }
    } else {
        None
    };

    let outcome = spawn_retry(entry.outbox.clone(), delivery_id.to_owned(), audit).await;
    let (status, feedback) = match outcome {
        RetryOutcome::Queued { audited } => {
            tracing::info!(
                outbox = %entry.name,
                namespace = %entry.outbox.namespace(),
                delivery_id = %delivery_id,
                actor = principal.as_ref().map(|p| p.0.actor_id()).unwrap_or("unknown"),
                correlation_id = corr.as_deref().unwrap_or(""),
                "nexus operator queued dead-letter webhook delivery for retry"
            );
            if audited {
                (
                    StatusCode::OK,
                    RetryFeedback::Ok(format!(
                        "Queued delivery {delivery_id} for retry in outbox {}.",
                        entry.name
                    )),
                )
            } else {
                tracing::error!(
                    outbox = %entry.name,
                    delivery_id = %delivery_id,
                    "webhook delivery was queued for retry but its required Nexus audit row did not commit"
                );
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    RetryFeedback::Err(format!(
                        "Queued delivery {delivery_id} for retry in outbox {}, but its audit record could not be committed.",
                        entry.name
                    )),
                )
            }
        }
        RetryOutcome::Refused(error) => {
            let (code, msg) = retry_error_response(&error);
            (code, RetryFeedback::Err(msg.to_string()))
        }
        RetryOutcome::Interrupted => (
            StatusCode::INTERNAL_SERVER_ERROR,
            RetryFeedback::Err(
                "The retry stopped before it reported; check the delivery's state.".to_string(),
            ),
        ),
    };

    let snapshots = collect_snapshots(&registry, tenant).await;
    let html = render_webhooks_page(&state, &headers, &snapshots, csrf_str, Some(&feedback));
    (status, Html(html))
}

/// Opens an ORM transaction holding the retry's audit row; the caller
/// commits it after the retry is queued and rolls it back otherwise.
/// What the audit row of one retry records besides its actor.
struct RetryAudit<'a> {
    delivery_id: &'a str,
    /// The outbox's tenant, recorded so a tenant-filtered audit export
    /// returns the retry.
    tenant_id: Option<&'a str>,
    correlation: Option<&'a str>,
}

async fn begin_retry_audit(
    principal: &NexusPrincipal,
    retry: &RetryAudit<'_>,
) -> Result<rullst_orm::db::Transaction<'static>, rullst_orm::Error> {
    let pool = rullst_orm::Orm::try_pool()?;
    let mut tx = rullst_orm::__begin_on(pool).await?;
    let audit = MutationAudit {
        principal,
        tenant_id: retry.tenant_id,
        table_name: "rullst_webhooks",
        action: "webhook_retry",
        record_key: auditable_record_key(retry.delivery_id),
        record_count: 1,
        correlation_id: retry.correlation,
    };
    append_mutation(&mut tx, &audit).await?;
    Ok(tx)
}
