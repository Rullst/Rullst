//! Rullst Studio: the local developer control room for a Rullst application.
//!
//! It serves bounded views under `/studio` from sources the application
//! supplies: a database inspector and ER diagram, OpenAPI reference, queue,
//! cache, feature-flag, configuration, request and trace views. [`run_studio`]
//! starts the debug-only server on `127.0.0.1:5555`; [`Studio`] with
//! [`LocalStudioAccess::loopback_only`] builds the same router for explicit
//! composition. Both reject release builds and any peer that is not verified as
//! loopback. There is no production or shared authentication mode.
//!
//! **Maturity: Extension**
//! ([tiers](https://rullst.github.io/Rullst/book/maturity.html)), optional and
//! supported for its documented scope. The default features are `drivers-all`
//! (every ORM driver) and `queue-sqlite` (Core's SQLite queue); with
//! `default-features = false`, `strict-sqlite`, `strict-postgres` or
//! `strict-mysql` selects one backend. Each of them enables `local`, the local
//! Studio (`Studio`, `run_studio` and its page modules). The non-default
//! `remote` feature builds the standalone `rullst-studio` binary for remote
//! projects; without `local` it builds neither the ORM nor the Capital and
//! Security crates. See the [crate
//! guide](https://rullst.github.io/Rullst/book/crates/studio.html) and the
//! [README](https://github.com/Rullst/Rullst/blob/main/rullst-studio/README.md).
//!
//! # Reporting problems
//!
//! If this crate does not behave as documented, open an issue at
//! <https://github.com/Rullst/Rullst/issues/new/choose> with the Rullst version,
//! enabled features, platform and a minimal reproduction, without secrets or
//! private data. Report security vulnerabilities privately as described in
//! [`SECURITY.md`](https://github.com/Rullst/Rullst/blob/main/SECURITY.md),
//! never in a public issue.
#![cfg_attr(docsrs, feature(doc_cfg))]

extern crate rullst_core as rullst;
#[cfg(feature = "local")]
use axum::Router;
#[cfg(feature = "local")]
use rullst_core::Queue;
#[cfg(feature = "local")]
use std::sync::Arc;

pub mod access;
#[cfg(feature = "local")]
pub mod ai_playground;
#[cfg(feature = "local")]
pub mod api_playground;
pub use access::{LocalStudioAccess, StudioBuildError};
#[cfg(any(feature = "local", feature = "remote"))]
mod assets;
#[cfg(feature = "local")]
pub mod cache_inspector;
#[cfg(feature = "local")]
pub mod data_browser;
#[cfg(feature = "local")]
pub use data_browser::run_studio;
#[cfg(feature = "local")]
pub mod distributed_traces;
#[cfg(feature = "local")]
pub mod env_viewer;
#[cfg(feature = "local")]
pub mod er_diagram;
#[cfg(feature = "local")]
pub mod feature_flags;
#[cfg(feature = "local")]
pub mod jobs_monitor;
#[cfg(feature = "local")]
pub mod logger;
#[cfg(feature = "local")]
pub mod migration_manager;
#[cfg(feature = "local")]
pub mod nl_sql;
#[cfg(feature = "local")]
pub mod radar_visualizer;
#[cfg(feature = "remote")]
pub mod remote;
/// The revenue dashboard (feature `capital`, on by default; the `rullst`
/// facade enables it with its own `capital` feature).
#[cfg(feature = "capital")]
pub mod revenue_dashboard;
#[cfg(feature = "local")]
pub mod security_radar;
#[cfg(feature = "local")]
pub mod traces_visualizer;

/// The local Studio builder (feature `local`, which every driver profile
/// enables).
#[cfg(feature = "local")]
pub struct Studio {
    openapi: Option<api_playground::Document>,
    queue: Option<Queue>,
    cache: Option<rullst_core::Cache>,
    distributed_traces: distributed_traces::DistributedTraceStore,
    #[cfg(feature = "ai")]
    ai_client: Option<rullst_ai::AiClient>,
}

#[cfg(feature = "local")]
impl Default for Studio {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "local")]
impl Studio {
    pub fn new() -> Self {
        Self {
            openapi: None,
            queue: None,
            cache: None,
            distributed_traces: distributed_traces::DistributedTraceStore::default(),
            #[cfg(feature = "ai")]
            ai_client: None,
        }
    }

    /// Mounts the API reference (`/studio/api`) for `openapi`: any value that
    /// serializes to an OpenAPI document, such as `ApiDoc::openapi()` of any
    /// utoipa version or a `serde_json::Value`. See [`api_playground`].
    pub fn with_openapi(mut self, openapi: impl serde::Serialize) -> Self {
        self.openapi = Some(api_playground::Document::new(&openapi));
        self
    }

    pub fn with_horizon(mut self, queue: Queue) -> Self {
        self.queue = Some(queue);
        self
    }

    /// Supplies a cache for metadata-only inspection and individual local
    /// invalidation. Cached values and bulk flush are never exposed by Studio.
    pub fn with_cache(mut self, cache: rullst_core::Cache) -> Self {
        self.cache = Some(cache);
        self
    }

    /// Supplies the bounded store shared with a separately mounted,
    /// authenticated distributed trace ingestion endpoint.
    pub fn with_distributed_traces(
        mut self,
        store: distributed_traces::DistributedTraceStore,
    ) -> Self {
        self.distributed_traces = store;
        self
    }

    /// Supplies an AI client for read-only natural-language-to-SQL drafting at
    /// `/studio/sql` (requires the `ai` feature, or `studio-ai` on `rullst`).
    /// Drafted SQL is strictly validated and requires explicit developer
    /// approval via an HMAC-signed token before execution.
    #[cfg(feature = "ai")]
    pub fn with_ai_client(mut self, client: rullst_ai::AiClient) -> Self {
        self.ai_client = Some(client);
        self
    }

    /// Builds Studio behind an explicit debug-only loopback access capability.
    /// Routes already include `/studio`; mount this router at the listener root.
    pub fn into_router(self, access: LocalStudioAccess) -> Result<Router, StudioBuildError> {
        let logger_state = Arc::new(logger::LoggerState::new());
        let cache_router = cache_inspector::router(self.cache)?;
        let nl_sql_router = nl_sql::router(
            #[cfg(feature = "ai")]
            self.ai_client,
        )?;
        let mut router = data_browser::router_with_capabilities(
            self.distributed_traces,
            cache_router,
            nl_sql_router,
        )
        .nest("/studio/requests", logger::router(logger_state.clone()))
        .nest("/studio/env", env_viewer::router())
        .nest("/studio/features", feature_flags::router())
        .nest("/studio/er", er_diagram::router())
        .merge(security_radar::stats_router());

        if let Some(openapi) = self.openapi {
            router = router.merge(api_playground::mount(openapi));
        }

        if let Some(queue) = self.queue {
            router = router.nest("/studio/jobs", jobs_monitor::router(queue));
        }

        router = router.layer(axum::middleware::from_fn_with_state(
            logger_state,
            logger::logger_middleware,
        ));
        access.protect_router(router)
    }
}

#[cfg(all(test, feature = "local"))]
mod tests {
    use super::*;
    #[cfg(debug_assertions)]
    use axum::{body::Body, http::Request};
    #[cfg(debug_assertions)]
    use tower::ServiceExt;
    use utoipa::openapi::OpenApi;

    #[cfg(debug_assertions)]
    #[tokio::test]
    async fn test_studio_builder_and_routes() {
        let studio = Studio::new();
        let router = studio
            .into_router(LocalStudioAccess::loopback_only())
            .expect("debug Studio router");
        let request = |uri: &'static str| {
            let mut request = Request::builder()
                .uri(uri)
                .header(axum::http::header::HOST, "127.0.0.1:5555")
                .body(Body::empty())
                .expect("valid request");
            request.extensions_mut().insert(axum::extract::ConnectInfo(
                "127.0.0.1:42000"
                    .parse::<std::net::SocketAddr>()
                    .expect("loopback peer"),
            ));
            request
        };
        let security_page = router
            .clone()
            .oneshot(request("/studio/security"))
            .await
            .expect("security page response");
        assert_eq!(security_page.status(), axum::http::StatusCode::OK);

        let security_stats = router
            .oneshot(request("/studio/security/stats"))
            .await
            .expect("security stats response");
        assert_eq!(security_stats.status(), axum::http::StatusCode::OK);

        let queue = Queue::sqlite("sqlite::memory:").await.unwrap();
        let openapi = OpenApi::default();

        let full_studio = Studio::default().with_openapi(openapi).with_horizon(queue);
        let _ = full_studio
            .into_router(LocalStudioAccess::loopback_only())
            .expect("debug full Studio router");
    }

    #[cfg(debug_assertions)]
    #[tokio::test]
    async fn configured_cache_and_trace_routes_render_real_bounded_state() {
        let cache = rullst_core::Cache::memory();
        cache
            .put("private:learner:7", "sensitive-value", Some(60))
            .await
            .expect("cache fixture");
        let trace_store =
            distributed_traces::DistributedTraceStore::new(8).expect("bounded trace store");
        trace_store
            .insert_batch(
                "lms-api",
                1_800_000_000,
                vec![distributed_traces::DistributedTraceSpanV1 {
                    trace_id: "0123456789abcdef0123456789abcdef".to_string(),
                    span_id: "0123456789abcdef".to_string(),
                    parent_span_id: None,
                    operation: "lessons.list".to_string(),
                    kind: distributed_traces::DistributedTraceKind::Sql,
                    started_at_unix_us: 1_800_000_000_000_000,
                    duration_us: 700,
                    status: distributed_traces::DistributedTraceStatus::Ok,
                }],
            )
            .expect("trace fixture");
        let router = Studio::new()
            .with_cache(cache)
            .with_distributed_traces(trace_store)
            .into_router(LocalStudioAccess::loopback_only())
            .expect("debug Studio router");
        let request = |uri: &'static str| {
            let mut request = Request::builder()
                .uri(uri)
                .header(axum::http::header::HOST, "127.0.0.1:5555")
                .body(Body::empty())
                .expect("valid request");
            request.extensions_mut().insert(axum::extract::ConnectInfo(
                "127.0.0.1:42000"
                    .parse::<std::net::SocketAddr>()
                    .expect("loopback peer"),
            ));
            request
        };

        let cache_response = router
            .clone()
            .oneshot(request("/studio/cache"))
            .await
            .expect("cache response");
        assert_eq!(cache_response.status(), axum::http::StatusCode::OK);
        let cache_body = axum::body::to_bytes(cache_response.into_body(), 512 * 1024)
            .await
            .expect("cache body");
        let cache_body = String::from_utf8(cache_body.to_vec()).expect("UTF-8 cache body");
        assert!(cache_body.contains("Cache Inspector"));
        assert!(cache_body.contains("15 bytes"));
        assert!(!cache_body.contains("private:learner:7"));
        assert!(!cache_body.contains("sensitive-value"));

        let trace_response = router
            .oneshot(request("/studio/traces"))
            .await
            .expect("trace response");
        assert_eq!(trace_response.status(), axum::http::StatusCode::OK);
        let trace_body = axum::body::to_bytes(trace_response.into_body(), 512 * 1024)
            .await
            .expect("trace body");
        let trace_body = String::from_utf8(trace_body.to_vec()).expect("UTF-8 trace body");
        assert!(trace_body.contains("Trace Inspector"));
        assert!(trace_body.contains("lms-api"));
        assert!(trace_body.contains("lessons.list"));
        assert!(trace_body.contains("1 retained"));
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn studio_builder_fails_closed_in_release() {
        assert!(matches!(
            Studio::new().into_router(LocalStudioAccess::loopback_only()),
            Err(StudioBuildError::LocalAccessRequiresDebugBuild)
        ));
        assert!(matches!(
            Studio::default()
                .with_openapi(OpenApi::default())
                .into_router(LocalStudioAccess::loopback_only()),
            Err(StudioBuildError::LocalAccessRequiresDebugBuild)
        ));
    }
}
