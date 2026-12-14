//! HTTP handlers for `/studio/sql`, `/studio/sql/draft`, and `/studio/sql/execute`.

use axum::{
    Extension, Form,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
};
use futures_util::TryStreamExt;
use serde::Deserialize;
use sqlx::{Column, Row};
use std::time::Duration;

use crate::access::VerifiedLocalStudioAccess;
use crate::data_browser::{
    db::{ensure_pool_initialized, get_any_value_as_string},
    limits::MAX_CELL_BYTES,
    studio_layout,
};

use super::approval::ApprovalSigner;
use super::guard::{MAX_NL_SQL_ROWS, validate_read_only_sql};
use super::views::{
    DraftPreview, QueryResults, SqlPageModel, render_sql_page, render_unavailable_page,
};

#[cfg(feature = "ai")]
use super::guard::{MAX_NL_PROMPT_BYTES, extract_sql_from_model_response};
#[cfg(feature = "ai")]
use crate::data_browser::db::{fetch_table_schema, fetch_tables};

pub(crate) const SQL_FORM_BODY_LIMIT: usize = 16 * 1024;
const QUERY_TIMEOUT: Duration = Duration::from_secs(5);
#[cfg(feature = "ai")]
const MAX_SCHEMA_TABLES: usize = 32;
#[cfg(feature = "ai")]
const MAX_SCHEMA_COLUMNS: usize = 32;

#[derive(Clone)]
pub(crate) struct NlSqlState {
    pub(crate) signer: ApprovalSigner,
    #[cfg(feature = "ai")]
    pub(crate) ai_client: Option<rullst_ai::AiClient>,
}

impl NlSqlState {
    fn ai_connected(&self) -> bool {
        #[cfg(feature = "ai")]
        {
            self.ai_client.is_some()
        }
        #[cfg(not(feature = "ai"))]
        {
            false
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DraftForm {
    #[serde(default)]
    prompt: Option<String>,
    #[serde(default)]
    sql: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ExecuteForm {
    sql: String,
    approval_token: String,
}

fn page_response(status: StatusCode, content: String, headers: &HeaderMap) -> Response {
    let html = if headers.contains_key("hx-request") {
        content
    } else {
        studio_layout(content, None, &[])
    };
    (status, Html(html)).into_response()
}

pub(crate) async fn unavailable_page(headers: HeaderMap) -> Response {
    page_response(
        StatusCode::OK,
        render_unavailable_page(
            "This data browser has no verified Studio SQL capability. Use Studio::new().into_router(LocalStudioAccess::loopback_only()).",
        ),
        &headers,
    )
}

pub(crate) async fn get_sql_page(State(state): State<NlSqlState>, headers: HeaderMap) -> Response {
    let model = SqlPageModel {
        ai_connected: state.ai_connected(),
        prompt_value: "",
        sql_value: "",
        draft: None,
        results: None,
        error: None,
    };
    page_response(StatusCode::OK, render_sql_page(&model), &headers)
}

fn error_response(
    status: StatusCode,
    ai_connected: bool,
    prompt_value: &str,
    sql_value: &str,
    message: &str,
    headers: &HeaderMap,
) -> Response {
    let model = SqlPageModel {
        ai_connected,
        prompt_value,
        sql_value,
        draft: None,
        results: None,
        error: Some(message),
    };
    page_response(status, render_sql_page(&model), headers)
}

pub(crate) async fn post_draft_sql(
    State(state): State<NlSqlState>,
    verified: Option<Extension<VerifiedLocalStudioAccess>>,
    headers: HeaderMap,
    Form(form): Form<DraftForm>,
) -> Response {
    if verified.is_none() {
        return StatusCode::FORBIDDEN.into_response();
    }

    let prompt_text = form.prompt.unwrap_or_default();
    let sql_text = form.sql.unwrap_or_default();
    let (candidate_sql, source_label) = if !prompt_text.trim().is_empty() {
        match draft_from_ai(&state, prompt_text.trim()).await {
            Ok(sql) => (sql, "AI Draft (Schema-Grounded)"),
            Err((status, message)) => {
                return error_response(
                    status,
                    state.ai_connected(),
                    &prompt_text,
                    &sql_text,
                    &message,
                    &headers,
                );
            }
        }
    } else {
        (sql_text.clone(), "Manual Read-Only Draft")
    };

    let normalized = match validate_read_only_sql(&candidate_sql) {
        Ok(sql) => sql,
        Err(err) => {
            return error_response(
                StatusCode::BAD_REQUEST,
                state.ai_connected(),
                &prompt_text,
                &candidate_sql,
                &err.to_string(),
                &headers,
            );
        }
    };

    let Ok(approval_token) = state.signer.sign(&normalized) else {
        return error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            state.ai_connected(),
            &prompt_text,
            &normalized,
            "Could not sign SQL approval token.",
            &headers,
        );
    };

    let draft = DraftPreview {
        sql: normalized.clone(),
        approval_token,
        source_label,
    };
    let model = SqlPageModel {
        ai_connected: state.ai_connected(),
        prompt_value: &prompt_text,
        sql_value: &normalized,
        draft: Some(&draft),
        results: None,
        error: None,
    };
    page_response(StatusCode::OK, render_sql_page(&model), &headers)
}

pub(crate) async fn post_execute_sql(
    State(state): State<NlSqlState>,
    verified: Option<Extension<VerifiedLocalStudioAccess>>,
    headers: HeaderMap,
    Form(form): Form<ExecuteForm>,
) -> Response {
    if verified.is_none() {
        return StatusCode::FORBIDDEN.into_response();
    }

    let normalized = match validate_read_only_sql(&form.sql) {
        Ok(sql) => sql,
        Err(err) => {
            return error_response(
                StatusCode::BAD_REQUEST,
                state.ai_connected(),
                "",
                &form.sql,
                &err.to_string(),
                &headers,
            );
        }
    };

    if !state.signer.verify(&normalized, &form.approval_token) {
        return error_response(
            StatusCode::FORBIDDEN,
            state.ai_connected(),
            "",
            &normalized,
            "Invalid or expired SQL approval token. Preview and explicitly approve the query again.",
            &headers,
        );
    }

    match execute_read_only_query(&normalized).await {
        Ok(results) => {
            let model = SqlPageModel {
                ai_connected: state.ai_connected(),
                prompt_value: "",
                sql_value: &normalized,
                draft: None,
                results: Some(&results),
                error: None,
            };
            page_response(StatusCode::OK, render_sql_page(&model), &headers)
        }
        Err((status, message)) => error_response(
            status,
            state.ai_connected(),
            "",
            &normalized,
            &message,
            &headers,
        ),
    }
}

async fn draft_from_ai(state: &NlSqlState, prompt: &str) -> Result<String, (StatusCode, String)> {
    #[cfg(feature = "ai")]
    {
        let Some(client) = state.ai_client.as_ref() else {
            return Err((
                StatusCode::SERVICE_UNAVAILABLE,
                "No AiClient is attached. Configure Studio::new().with_ai_client(client) first."
                    .to_string(),
            ));
        };
        if prompt.len() > MAX_NL_PROMPT_BYTES {
            return Err((
                StatusCode::BAD_REQUEST,
                format!("Natural-language prompt exceeds the {MAX_NL_PROMPT_BYTES}-byte limit."),
            ));
        }

        let schema_context = build_schema_prompt().await;
        let driver = rullst_core::db::safe_driver().unwrap_or("sqlite");
        let system_prompt = format!(
            "You are a read-only SQL assistant for Rullst Studio ({driver} dialect). \
             Return ONLY a single read-only SELECT (or WITH ... SELECT) SQL query without comments, \
             explanations, or semicolons. Never emit INSERT, UPDATE, DELETE, DROP, ALTER, CREATE, \
             PRAGMA, or locking clauses. Limit results to at most {MAX_NL_SQL_ROWS} rows.\n\n\
             Database schema:\n{schema_context}"
        );

        let response = client
            .chat()
            .system(system_prompt)
            .user(prompt)
            .send()
            .await
            .map_err(|_| {
                (
                    StatusCode::BAD_GATEWAY,
                    "AI provider could not draft SQL; check your provider configuration or guardrails."
                        .to_string(),
                )
            })?;
        Ok(extract_sql_from_model_response(&response))
    }
    #[cfg(not(feature = "ai"))]
    {
        let _ = (state, prompt);
        Err((
            StatusCode::SERVICE_UNAVAILABLE,
            "Enable the `studio-ai` feature (or `rullst-studio/ai`) and call Studio::with_ai_client to draft SQL from natural language.".to_string(),
        ))
    }
}

#[cfg(feature = "ai")]
async fn build_schema_prompt() -> String {
    let Ok(pool) = ensure_pool_initialized().await else {
        return "(no database connected)".to_string();
    };
    let driver = rullst_core::db::safe_driver().unwrap_or("sqlite");
    let Ok(tables) = fetch_tables().await else {
        return "(schema unavailable)".to_string();
    };
    if tables.is_empty() {
        return "(no tables found)".to_string();
    }
    let mut lines = Vec::with_capacity(tables.len().min(MAX_SCHEMA_TABLES));
    for table in tables.into_iter().take(MAX_SCHEMA_TABLES) {
        match fetch_table_schema(pool, driver, &table).await {
            Ok(schema) => {
                let cols: Vec<String> = schema
                    .columns
                    .into_iter()
                    .take(MAX_SCHEMA_COLUMNS)
                    .map(|col| col.name)
                    .collect();
                lines.push(format!("- {table}({})", cols.join(", ")));
            }
            Err(_) => lines.push(format!("- {table}")),
        }
    }
    lines.join("\n")
}

async fn execute_read_only_query(sql: &str) -> Result<QueryResults, (StatusCode, String)> {
    let pool = ensure_pool_initialized().await.map_err(|_| {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            "Database pool is not initialized.".to_string(),
        )
    })?;
    let driver = rullst_core::db::safe_driver().unwrap_or("sqlite");

    let run = async {
        let mut tx = pool.begin().await?;
        if matches!(driver, "postgres" | "mysql") {
            sqlx::query("SET TRANSACTION READ ONLY")
                .execute(&mut *tx)
                .await?;
        }

        let (columns, rows, truncated) = fetch_bounded_rows(&mut tx, sql).await?;

        // Always roll back so no database side effects can ever persist.
        let _ = tx.rollback().await;
        Ok::<QueryResults, sqlx::Error>(QueryResults {
            sql: sql.to_string(),
            columns,
            rows,
            truncated,
        })
    };

    match tokio::time::timeout(QUERY_TIMEOUT, run).await {
        Ok(Ok(results)) => Ok(results),
        Ok(Err(_)) => Err((
            StatusCode::BAD_REQUEST,
            "Database rejected the read-only query; verify table and column names.".to_string(),
        )),
        Err(_) => Err((
            StatusCode::GATEWAY_TIMEOUT,
            "Read-only query exceeded the 5-second execution limit.".to_string(),
        )),
    }
}

async fn fetch_bounded_rows(
    conn: &mut <rullst_orm::RullstDatabase as sqlx::Database>::Connection,
    sql: &str,
) -> Result<(Vec<String>, Vec<Vec<String>>, bool), sqlx::Error> {
    let mut columns: Vec<String> = Vec::new();
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut truncated = false;

    let mut qb = sqlx::QueryBuilder::<rullst_orm::RullstDatabase>::new(sql);
    let mut stream = qb.build().fetch(conn);
    while let Some(row) = stream.try_next().await? {
        if columns.is_empty() {
            columns = row
                .columns()
                .iter()
                .map(|col| col.name().to_string())
                .collect();
        }
        if rows.len() == MAX_NL_SQL_ROWS {
            truncated = true;
            break;
        }
        let values = (0..columns.len())
            .map(|idx| truncate_cell(get_any_value_as_string(&row, idx)))
            .collect();
        rows.push(values);
    }

    Ok((columns, rows, truncated))
}

pub(crate) fn truncate_cell(value: String) -> String {
    if value.len() <= MAX_CELL_BYTES {
        return value;
    }
    let mut end = MAX_CELL_BYTES;
    while end > 0 && !value.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &value[..end])
}
