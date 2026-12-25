//! Studio Control Center & Data Browser Module

pub(crate) mod cells;
pub mod db;
pub mod handlers;
mod identifiers;
pub mod layout;
pub(crate) mod limits;
pub(crate) mod pool;
pub(crate) mod portable;
mod search;

#[cfg(test)]
mod listen_tests;
#[cfg(test)]
mod tests;

pub use db::{TableQuery, ensure_pool_initialized, resolve_db_url};
pub use handlers::*;
pub use layout::studio_layout;

use axum::{Router, extract::DefaultBodyLimit};
use std::io::Write as _;

/// Raw Studio browser routes, without an authentication boundary.
///
/// Supports root composition and nesting under `/studio`, including the row
/// mutation routes that table forms post to. Assets follow the same access
/// layers as the browser; cache inspection is explicitly unavailable.
/// Prefer [`crate::Studio::into_router`] for the supported local development
/// boundary. Do not expose this raw router publicly without your own policy.
pub fn router() -> Router {
    router_with_trace_store(crate::distributed_traces::DistributedTraceStore::default())
}

/// Builds the Studio router against an explicitly supplied distributed trace store.
pub fn router_with_trace_store(
    trace_store: crate::distributed_traces::DistributedTraceStore,
) -> Router {
    router_with_capabilities(
        trace_store,
        crate::cache_inspector::unavailable_router(),
        crate::nl_sql::unavailable_router(),
    )
}

/// Internal composition point: install cache and read-only SQL assistant routes
/// once, whether disconnected or supplied by the full, subsequently
/// access-protected Studio builder.
pub(crate) fn router_with_capabilities(
    trace_store: crate::distributed_traces::DistributedTraceStore,
    cache_router: Router,
    nl_sql_router: Router,
) -> Router {
    // The revenue JSON exists only with the `capital` feature.
    #[cfg(feature = "capital")]
    let revenue = Router::new().route(
        "/api/revenue",
        axum::routing::get(crate::revenue_dashboard::api_revenue_handler),
    );
    #[cfg(not(feature = "capital"))]
    let revenue = Router::new();
    Router::new()
        // Dashboard
        .route("/", axum::routing::get(handle_dashboard))
        .route("/studio", axum::routing::get(handle_dashboard))
        // Tables Data Browser
        // rullst-access: admin — composed behind LocalStudioAccess::protect_router.
        .route("/tables/{table}", axum::routing::get(handle_table))
        // rullst-access: admin — composed behind LocalStudioAccess::protect_router.
        .route("/studio/tables/{table}", axum::routing::get(handle_table))
        // These handlers additionally require the request-local proof inserted
        // by LocalStudioAccess after its loopback and same-origin checks. Row
        // forms post to `/studio/tables/...`, which reaches the unprefixed
        // routes when the raw browser is nested under `/studio`.
        .route(
            // rullst-access: admin — composed behind LocalStudioAccess::protect_router.
            "/tables/{table}/rows/update",
            axum::routing::post(handle_table_update)
                .layer(DefaultBodyLimit::max(MUTATION_BODY_LIMIT)),
        )
        .route(
            // rullst-access: admin — composed behind LocalStudioAccess::protect_router.
            "/studio/tables/{table}/rows/update",
            axum::routing::post(handle_table_update)
                .layer(DefaultBodyLimit::max(MUTATION_BODY_LIMIT)),
        )
        .route(
            // rullst-access: admin — composed behind LocalStudioAccess::protect_router.
            "/tables/{table}/rows/delete",
            axum::routing::post(handle_table_delete)
                .layer(DefaultBodyLimit::max(MUTATION_BODY_LIMIT)),
        )
        .route(
            // rullst-access: admin — composed behind LocalStudioAccess::protect_router.
            "/studio/tables/{table}/rows/delete",
            axum::routing::post(handle_table_delete)
                .layer(DefaultBodyLimit::max(MUTATION_BODY_LIMIT)),
        )
        // Core Studio Navigation Routes
        .route(
            "/migrations",
            axum::routing::get(handle_studio_tools_migrations),
        )
        .route(
            "/studio/migrations",
            axum::routing::get(handle_studio_tools_migrations),
        )
        .route("/ai", axum::routing::get(handle_studio_tools_ai))
        .route("/studio/ai", axum::routing::get(handle_studio_tools_ai))
        .route(
            "/security",
            axum::routing::get(handle_studio_tools_security),
        )
        .route(
            "/studio/security",
            axum::routing::get(handle_studio_tools_security),
        )
        .route("/radar", axum::routing::get(handle_studio_radar))
        .route("/studio/radar", axum::routing::get(handle_studio_radar))
        .route("/capital", axum::routing::get(handle_studio_capital))
        .route("/studio/capital", axum::routing::get(handle_studio_capital))
        .route(
            "/traces",
            axum::routing::get(handle_studio_traces_with_store),
        )
        .route(
            "/studio/traces",
            axum::routing::get(handle_studio_traces_with_store),
        )
        // API endpoints
        .route(
            "/api/radar",
            axum::routing::get(crate::radar_visualizer::api_radar_handler),
        )
        .route(
            "/metrics",
            axum::routing::get(rullst_core::radar::prometheus_metrics_handler),
        )
        .route(
            "/api/traces",
            axum::routing::get(handle_studio_traces_with_store),
        )
        .with_state(trace_store)
        .merge(revenue)
        // Axum strips /studio when callers nest the raw browser. Keep both
        // path forms, matching the existing browser page aliases.
        .nest("/assets", crate::assets::router())
        .nest("/studio/assets", crate::assets::router())
        .nest("/cache", cache_router.clone())
        .nest("/studio/cache", cache_router)
        .nest("/sql", nl_sql_router.clone())
        .nest("/studio/sql", nl_sql_router)
}

pub trait IntoStudioPort {
    fn into_port(self) -> u16;
}

impl IntoStudioPort for u16 {
    fn into_port(self) -> u16 {
        self
    }
}

impl IntoStudioPort for &str {
    fn into_port(self) -> u16 {
        if self.trim().is_empty() {
            5555
        } else {
            self.trim().parse::<u16>().unwrap_or(5555)
        }
    }
}

impl IntoStudioPort for String {
    fn into_port(self) -> u16 {
        self.as_str().into_port()
    }
}

impl IntoStudioPort for Option<u16> {
    fn into_port(self) -> u16 {
        self.unwrap_or(5555)
    }
}

/// A listener on loopback `port`, and the address it has.
async fn listen(port: u16) -> std::io::Result<(tokio::net::TcpListener, std::net::SocketAddr)> {
    let listener = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port)).await?;
    let address = listener.local_addr()?;
    Ok((listener, address))
}

/// Run Rullst Studio standalone dev server on specified port (default 5555).
///
/// Prints its address to stdout once it listens there, so a port in use or a
/// refused configuration is only the returned error (since 13.1.0).
pub async fn run_studio(
    port: impl IntoStudioPort,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let port_num = port.into_port();
    let app = crate::Studio::new().into_router(crate::LocalStudioAccess::loopback_only())?;
    let (listener, address) = listen(port_num).await?;
    // Not `println!`, which panics when stdout is closed.
    let _ = writeln!(
        std::io::stdout(),
        "📊 Rullst Studio running on http://{address}"
    );
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .await?;
    Ok(())
}
