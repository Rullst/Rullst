//! Read-only natural-language-to-SQL assistant for local Studio (`/studio/sql`).
//!
//! Drafts SQL from natural language (when the `ai` feature is enabled and an
//! [`rullst_ai::AiClient`] is attached via [`crate::Studio::with_ai_client`])
//! or validates a developer-supplied read-only `SELECT` query, presents the
//! normalized SQL for inspection with a process-bound HMAC approval token, and
//! executes it only after explicit approval.
//!
//! Two layers keep an approved statement from writing. The guard screens the
//! text; it is a word scan, not a parser, and does not vet functions. The
//! executor then runs the statement read-only in the database itself, on a
//! connection that never returns to the application's pool, so a statement
//! the guard misjudged is refused by the engine. Studio shows at most
//! [`MAX_NL_SQL_ROWS`] rows and waits 5 seconds.

mod approval;
mod executor;
pub mod guard;
mod handlers;
#[cfg(any(feature = "drivers-all", feature = "strict-sqlite"))]
mod sqlite;
mod views;

#[cfg(test)]
mod executor_tests;
#[cfg(test)]
mod guard_tests;
#[cfg(test)]
mod handlers_tests;
#[cfg(test)]
#[cfg(any(feature = "drivers-all", feature = "strict-sqlite"))]
mod sqlite_memory_tests;
#[cfg(test)]
#[cfg(any(feature = "drivers-all", feature = "strict-sqlite"))]
mod sqlite_tests;
#[cfg(test)]
mod tests;

use axum::{
    Router,
    extract::DefaultBodyLimit,
    routing::{get, post},
};

pub use guard::{
    MAX_NL_PROMPT_BYTES, MAX_NL_SQL_BYTES, MAX_NL_SQL_ROWS, SqlGuardError,
    extract_sql_from_model_response, validate_read_only_sql,
};

use approval::ApprovalSigner;
use handlers::{
    NlSqlState, SQL_FORM_BODY_LIMIT, get_sql_page, post_draft_sql, post_execute_sql,
    unavailable_page,
};

/// Raw data-browser fallback: navigation remains reachable without generating
/// approval tokens or exposing query execution.
pub(crate) fn unavailable_router() -> Router {
    Router::new().route("/", get(unavailable_page))
}

/// Builds the verified local SQL assistant router mounted at `/studio/sql`.
pub(crate) fn router(
    #[cfg(feature = "ai")] ai_client: Option<rullst_ai::AiClient>,
) -> Result<Router, crate::StudioBuildError> {
    let state = NlSqlState {
        signer: ApprovalSigner::new()?,
        #[cfg(feature = "ai")]
        ai_client,
    };
    Ok(Router::new()
        .route("/", get(get_sql_page))
        .route(
            "/draft",
            post(post_draft_sql).layer(DefaultBodyLimit::max(SQL_FORM_BODY_LIMIT)),
        )
        .route(
            "/execute",
            post(post_execute_sql).layer(DefaultBodyLimit::max(SQL_FORM_BODY_LIMIT)),
        )
        .with_state(state))
}
