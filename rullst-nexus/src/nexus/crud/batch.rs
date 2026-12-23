//! Bounded batch mutations for registered Nexus models.

use axum::{
    extract::{Extension, Path, RawForm, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use std::sync::Arc;

use crate::nexus::NexusPrincipal;
use crate::nexus::audit::{MutationAudit, append_mutation, auditable_record_key, correlation_id};
use crate::nexus::crud::dialect::{placeholder, tenant_predicate};
use crate::nexus::crud::handlers::tenant_for_entry;
use crate::nexus::crud::key::{RecordKey, keys_predicate};
use crate::nexus::crud::masked::is_masked_address;
use crate::nexus::crud::mutation::masked_key;
use crate::nexus::crud::query::{BatchActionForm, find_entry, sanitize_identifier};
use crate::nexus::types::{FieldKind, NexusAuditPolicy, NexusState, RegistryEntry};
use rullst_core::security::TenantContext;

const MAX_BATCH_RECORDS: usize = 1_000;
const MAX_BATCH_FORM_BYTES: usize = 64 * 1024;

fn decode_form_component(value: &str) -> Result<String, &'static str> {
    let spaces_restored = value.replace('+', " ");
    urlencoding::decode(&spaces_restored)
        .map(|decoded| decoded.into_owned())
        .map_err(|_| "Batch form contains invalid UTF-8 encoding")
}

fn parse_batch_form(bytes: &[u8]) -> Result<BatchActionForm, &'static str> {
    if bytes.len() > MAX_BATCH_FORM_BYTES {
        return Err("Batch form exceeds the 64 KiB limit");
    }
    let body = std::str::from_utf8(bytes).map_err(|_| "Batch form must be valid UTF-8")?;
    let mut action = None;
    let mut selected_ids = Vec::new();

    for pair in body.split('&').filter(|pair| !pair.is_empty()) {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        let key = decode_form_component(key)?;
        let value = decode_form_component(value)?;
        match key.as_str() {
            "action" if action.is_none() => action = Some(value),
            "action" => return Err("Batch form contains duplicate actions"),
            "selected_ids" => {
                if selected_ids.len() >= MAX_BATCH_RECORDS {
                    return Err("Too many records selected for one batch operation");
                }
                if value.is_empty() || value.len() > 256 {
                    return Err("Batch record IDs must contain between 1 and 256 bytes");
                }
                selected_ids.push(value);
            }
            // The search input shares the surrounding HTML form; a CSRF form token may also be
            // supplied by hosts that do not use the header-based flow.
            "q" | "_token" => {}
            _ => return Err("Batch form contains an unsupported field"),
        }
    }

    Ok(BatchActionForm {
        action: action.ok_or("Batch action is required")?,
        selected_ids,
    })
}

/// The conventional active flag, only when the form policy would also accept
/// a write to it: hidden and readonly fields are protected.
fn deactivation_field(entry: &RegistryEntry) -> Option<&'static str> {
    entry
        .fields
        .iter()
        .find(|field| {
            matches!(field.kind, FieldKind::Boolean)
                && matches!(field.name, "is_active" | "active")
                && !field.readonly
                && !field.hidden
        })
        .map(|field| field.name)
}

/// Reports whether a registered model exposes a conventional writable active flag.
pub(crate) fn supports_deactivation(entry: &RegistryEntry) -> bool {
    deactivation_field(entry).is_some()
}

fn build_batch_sql(
    entry: &RegistryEntry,
    action: &str,
    selected_count: usize,
    driver: &str,
    tenant_scoped: bool,
) -> Option<String> {
    if selected_count == 0 || selected_count > MAX_BATCH_RECORDS {
        return None;
    }

    let table = sanitize_identifier(entry.table);
    let selected = keys_predicate(entry, selected_count, driver);

    let tenant_predicate = if tenant_scoped {
        let tenant_column = entry.tenant_column?;
        // The key values of every selected record come first.
        let position = selected_count * entry.key_columns().len() + 1;
        format!(
            " AND {}",
            tenant_predicate(tenant_column, &placeholder(position, driver), driver)
        )
    } else {
        String::new()
    };

    match action {
        "delete" => Some(format!(
            "DELETE FROM {table} WHERE {selected}{tenant_predicate}"
        )),
        "deactivate" => deactivation_field(entry).map(|field| {
            let field = sanitize_identifier(field);
            // PostgreSQL has no assignment cast from `boolean` to the INTEGER
            // columns `Blueprint::boolean` creates; an untyped '0' literal is
            // accepted by INTEGER and BOOLEAN columns alike.
            let inactive = if driver == "postgres" { "'0'" } else { "FALSE" };
            format!("UPDATE {table} SET {field} = {inactive} WHERE {selected}{tenant_predicate}")
        }),
        _ => None,
    }
}

/// The keys each statement of a batch changes: all of them at once, or one by
/// one when every record is audited with its key. A key selected twice is then
/// changed and recorded once, and the keys are taken in one order, whatever
/// order they were submitted in, so that two batches that share records wait
/// for each other instead of deadlocking. Case does not decide the order,
/// because a MySQL or MariaDB collation may read `Ana` and `ana` as one key.
/// Batches that spell a key with and without an accent may still deadlock
/// there; the database then rolls one back whole.
fn audit_groups<'k, 'a>(
    keys: &'k [RecordKey<'a>],
    policy: NexusAuditPolicy,
) -> Vec<&'k [RecordKey<'a>]> {
    if policy != NexusAuditPolicy::RequiredPerRecord {
        return vec![keys];
    }
    let mut groups = keys.chunks(1).collect::<Vec<_>>();
    groups.sort_by_cached_key(|group| {
        let text = group.iter().map(RecordKey::text).collect::<String>();
        (text.to_lowercase(), text)
    });
    groups.dedup_by(|next, kept| {
        let texts = kept.iter().map(RecordKey::text);
        next.iter().map(RecordKey::text).eq(texts)
    });
    groups
}

/// Whether the audit can name every record of the batch, when it has to.
fn audit_can_name(keys: &[RecordKey<'_>], policy: NexusAuditPolicy) -> bool {
    policy != NexusAuditPolicy::RequiredPerRecord
        || keys
            .iter()
            .all(|key| auditable_record_key(key.text()).is_some())
}

/// POST /nexus/table/{table}/batch — applies a bounded delete or deactivate operation.
#[cfg_attr(mutants, mutants::skip)]
pub async fn nexus_batch_action(
    State(state): State<Arc<NexusState>>,
    Path(table): Path<String>,
    Extension(principal): Extension<NexusPrincipal>,
    tenant: Option<Extension<TenantContext>>,
    headers: axum::http::HeaderMap,
    RawForm(raw_form): RawForm,
) -> Response {
    let form = match parse_batch_form(&raw_form) {
        Ok(form) => form,
        Err(error) => return (StatusCode::BAD_REQUEST, error).into_response(),
    };
    let entry = match find_entry(&state, &table) {
        Some(entry) => entry,
        None => return (StatusCode::NOT_FOUND, "Table not found").into_response(),
    };
    let tenant_id = match tenant_for_entry(entry, tenant.as_ref().map(|value| &value.0)) {
        Ok(tenant_id) => tenant_id,
        Err(error) => return error.into_response(),
    };
    let redirect = format!("/nexus/table/{}", urlencoding::encode(entry.table));

    if form.selected_ids.is_empty() {
        return axum::response::Redirect::to(&redirect).into_response();
    }
    if form.selected_ids.len() > MAX_BATCH_RECORDS {
        return (
            StatusCode::PAYLOAD_TOO_LARGE,
            "Too many records selected for one batch operation",
        )
            .into_response();
    }

    if form.selected_ids.iter().any(|id| is_masked_address(id)) {
        return masked_key();
    }

    // Every key must be valid for the primary-key kind; a numeric key is a
    // canonical integer, never a spelling that selects a different record.
    let Some(keys) = form
        .selected_ids
        .iter()
        .map(|id| RecordKey::parse(entry, id))
        .collect::<Option<Vec<_>>>()
    else {
        return (
            StatusCode::BAD_REQUEST,
            "Batch record IDs must match the primary-key type",
        )
            .into_response();
    };

    if !audit_can_name(&keys, state.audit_policy) {
        return (
            StatusCode::BAD_REQUEST,
            "The audit cannot record the key of a selected record: it is longer than 256 bytes, \
             starts or ends with a space, or contains a control character.",
        )
            .into_response();
    }

    let Some(pool) = rullst_core::db::safe_pool() else {
        return (StatusCode::INTERNAL_SERVER_ERROR, "Database not configured").into_response();
    };
    let driver = rullst_core::db::safe_driver().unwrap_or("sqlite");
    let action = match form.action.as_str() {
        "delete" => "batch_delete",
        _ => "batch_deactivate",
    };
    let correlation_id = correlation_id(&headers);
    let mut transaction = match rullst_orm::__begin_on(pool).await {
        Ok(transaction) => transaction,
        Err(_) => return batch_failure(entry.table),
    };
    let mut changed = 0;
    for group in audit_groups(&keys, state.audit_policy) {
        let Some(sql) = build_batch_sql(
            entry,
            &form.action,
            group.len(),
            driver,
            tenant_id.is_some(),
        ) else {
            let _ = transaction.rollback().await;
            return (StatusCode::BAD_REQUEST, "Unsupported batch action").into_response();
        };
        let mut query = rullst_orm::_sqlx::query(rullst_orm::_sqlx::AssertSqlSafe(sql.as_str()));
        for key in group {
            query = key.bind(query);
        }
        if let Some(tenant_id) = tenant_id {
            query = query.bind(tenant_id);
        }
        let record_count = match query.execute(&mut *transaction).await {
            Ok(result) => result.rows_affected(),
            Err(_) => {
                let _ = transaction.rollback().await;
                return batch_failure(entry.table);
            }
        };
        if record_count == 0 {
            continue;
        }
        changed += record_count;
        if !state.audit_policy.is_required() {
            continue;
        }
        let audit = MutationAudit {
            principal: &principal,
            tenant_id,
            table_name: entry.table,
            action,
            record_key: match (state.audit_policy, group) {
                (NexusAuditPolicy::RequiredPerRecord, [key]) => auditable_record_key(key.text()),
                _ => None,
            },
            record_count,
            correlation_id: correlation_id.as_deref(),
        };
        if append_mutation(&mut transaction, &audit).await.is_err() {
            let _ = transaction.rollback().await;
            tracing::error!(table = entry.table, action, "Nexus batch audit failed");
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                "The operation was not committed because durable audit is unavailable.",
            )
                .into_response();
        }
    }
    if changed == 0 {
        let _ = transaction.rollback().await;
        return (StatusCode::NOT_FOUND, "No selected records were found.").into_response();
    }
    if transaction.commit().await.is_err() {
        return batch_failure(entry.table);
    }

    axum::response::Redirect::to(&redirect).into_response()
}

fn batch_failure(table: &str) -> Response {
    tracing::error!(table, "Nexus batch database operation failed");
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        "The requested batch operation could not be completed.",
    )
        .into_response()
}

#[cfg(test)]
mod tests;
