//! Application server bootstrap, hot-reloader, and Tower middleware integration.

mod access_log;
mod access_log_writer;
/// Fluent server builder and HTTP runner.
pub mod builder;
pub(crate) mod console;
pub(crate) mod database_url;
mod dev_errors;
mod dev_reload;
pub(crate) mod dev_telemetry;
/// Dynamic library router loader for hot-reload mode; `Server` uses it.
pub(crate) mod dylib_loader;
/// Atomic hot-swappable Tower service.
pub mod hotswap;
mod limits;
mod project_settings;
mod scheduler_supervision;
/// Server-level HTTP middlewares (HMR script injection, static asset compression).
pub mod server_middleware;
mod stack;
mod startup_migrations;
mod static_cache;
mod traffic;
mod unmatched;

pub(crate) use access_log::{Refusal, refused};
pub(crate) use limits::StreamEnd;
pub(crate) use static_cache::is_fingerprinted;
pub(crate) use traffic::BaselineAdmission;

#[cfg(test)]
pub(crate) static TEST_ENV_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[cfg(test)]
mod tests;

pub use crate::Router;
// Used by `rullst-studio`.
#[doc(hidden)]
pub use builder::read_optional_environment_variable;
pub use builder::{Server, ServerError};
#[cfg(feature = "orm")]
// Used by `rullst-studio`.
#[doc(hidden)]
pub use database_url::resolve_project_database_url;
// Used by `rullst-studio` and `rullst-nexus`.
#[doc(hidden)]
pub use dev_telemetry::is_proxied_request;
pub use hotswap::HotSwapService;
// Used by `rullst-mail`.
#[doc(hidden)]
pub use project_settings::{ProjectSettings, read_project_setting};
pub use server_middleware::{inject_hmr_script, zstd_static_middleware};

// ─── Dependency Shielding cascades (Roadmap Milestone 8) ────────────────────
pub use axum::{
    body::{Body, Bytes},
    extract::{DefaultBodyLimit, Extension, Form, Json, Path, Query, Request, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, Uri, header},
    middleware::{self, Next, from_fn},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{delete, get, patch, post, put},
};
