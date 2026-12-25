//! The runtime of the Rullst framework: the HTTP [`Server`] and Axum-based
//! [`Router`] (with the [`routes!`] and [`html!`] macros), the default
//! security baseline, configuration, health and lifecycle probes, queues,
//! scheduling, caching, storage, realtime channels with Server-Sent Events,
//! i18n and process telemetry.
//!
//! **Maturity: Core**
//! ([tiers](https://rullst.github.io/Rullst/book/maturity.html)). Most
//! applications use the `rullst` facade, which re-exports this crate; depend on
//! `rullst-core` directly for a plugin or middleware crate.
//!
//! Core is runtime-only by default. Optional features add integrations: `orm`
//! (with `drivers-all` or one `strict-sqlite`, `strict-postgres` or
//! `strict-mysql` backend), `queue-sqlite`, `queue-redis`, `cache-redis` (or
//! `redis` for both), `scheduler-tz`, `storage-s3`, `storage-multipart` and
//! `telemetry`. docs.rs builds this page with all of them, using
//! `drivers-all` for the ORM, and labels each item with the features it needs.
//! The [crate guide](https://rullst.github.io/Rullst/book/crates/core.html) and the
//! [README](https://github.com/Rullst/Rullst/blob/main/rullst-core/README.md)
//! describe each capability and its limits.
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
// `println!` and `eprintln!` panic when the stream fails, as when the program
// that read it has exited.
#![cfg_attr(not(test), deny(clippy::print_stdout, clippy::print_stderr))]
#![allow(
    clippy::collapsible_if,
    clippy::unnecessary_map_or,
    clippy::redundant_async_block
)]
#![deny(clippy::unwrap_used, clippy::expect_used)]
#![warn(missing_docs)]
extern crate self as rullst;

/// Rullst application and server configuration models.
pub mod config;
pub mod db;
pub mod edge;

#[cfg(all(not(target_arch = "wasm32"), feature = "orm"))]
/// Artisan command-line migrations and seed execution helpers.
pub mod artisan;
#[cfg(not(target_arch = "wasm32"))]
pub mod assets;
#[cfg(not(target_arch = "wasm32"))]
pub mod cache;
#[cfg(not(target_arch = "wasm32"))]
pub mod cache_control;
#[cfg(not(target_arch = "wasm32"))]
/// Agentic DevOps Engine & Infrastructure Tuning (Milestone 20).
pub mod devops;
#[cfg(not(target_arch = "wasm32"))]
/// Type-indexed dependency injection container.
pub mod di;
#[cfg(not(target_arch = "wasm32"))]
mod error_buffer;
#[cfg(not(target_arch = "wasm32"))]
/// HTML visual logging and runtime console for development mode.
pub mod error_console;
#[cfg(not(target_arch = "wasm32"))]
/// Feature flagging management and drivers.
pub mod feature;
#[cfg(not(target_arch = "wasm32"))]
/// Kubernetes and Cloud-Native Health Probes.
pub mod health;
#[cfg(not(target_arch = "wasm32"))]
/// Fast compile-time HTML rendering utilities.
pub mod html;
#[cfg(not(target_arch = "wasm32"))]
/// HTMX helpers for rapid reactive UI design.
pub mod htmx;
#[cfg(not(target_arch = "wasm32"))]
pub mod i18n;
#[cfg(not(target_arch = "wasm32"))]
/// Process readiness and graceful request-drain coordination.
pub mod lifecycle;
#[cfg(not(target_arch = "wasm32"))]
pub mod monitor;
#[cfg(not(target_arch = "wasm32"))]
/// Multitenancy request routing and tenant state isolation layers.
pub mod multitenant;
#[cfg(not(target_arch = "wasm32"))]
/// Canonical production middleware ordering contract.
pub mod production;
#[cfg(not(target_arch = "wasm32"))]
pub mod pwa;
pub mod query_patterns;
#[cfg(not(target_arch = "wasm32"))]
pub mod queue;
#[cfg(not(target_arch = "wasm32"))]
/// Rullst Radar Kernel-Level Telemetry & Tokio runtime visualizer.
pub mod radar;
#[cfg(not(target_arch = "wasm32"))]
/// Native Real-Time Engine (Channels, Broadcast, Presence).
pub mod realtime;
#[cfg(all(
    not(target_arch = "wasm32"),
    any(feature = "cache-redis", feature = "queue-redis")
))]
mod redis_connection;
#[cfg(not(target_arch = "wasm32"))]
/// Network and service resilience (rate limits, traffic shield, load shedding).
pub mod resilience;
#[cfg(not(target_arch = "wasm32"))]
#[doc(hidden)]
/// RFC 3339 text as chrono wrote and read it; shared by the Rullst crates,
/// not part of the public API.
pub mod rfc3339;
#[cfg(not(target_arch = "wasm32"))]
/// High-performance application routers built on Axum.
pub mod routing;
#[cfg(not(target_arch = "wasm32"))]
/// Interactive Scalar API documentation UI.
pub mod scalar;
#[cfg(not(target_arch = "wasm32"))]
pub mod scheduler;
#[cfg(not(target_arch = "wasm32"))]
/// CSRF tokens, CORS, and response headers security policies.
pub mod security;
#[cfg(not(target_arch = "wasm32"))]
/// Rullst HTTP web server core engine.
pub mod server;
#[cfg(not(target_arch = "wasm32"))]
/// File and cloud storage abstraction layer.
pub mod storage;
#[cfg(not(target_arch = "wasm32"))]
/// Rullst OpenTelemetry and Tracing.
pub mod telemetry;
#[cfg(not(target_arch = "wasm32"))]
/// Distributed Tracing Spans Collector.
pub mod telemetry_spans;
#[cfg(all(test, not(target_arch = "wasm32")))]
#[allow(clippy::expect_used)]
mod test_logging;
#[cfg(not(target_arch = "wasm32"))]
/// Scaffolding tools for robust integration testing.
pub mod testing;
#[cfg(not(target_arch = "wasm32"))]
mod tls_provider;
#[cfg(not(target_arch = "wasm32"))]
pub mod uploads;
#[cfg(not(target_arch = "wasm32"))]
/// Strongly-typed request validation extractors.
pub mod validation;
#[cfg(not(target_arch = "wasm32"))]
#[doc(hidden)]
/// CPU-bound work for async callers on a few threads; shared by the Rullst
/// crates, not part of the public API.
pub mod work_queue;
#[cfg(not(target_arch = "wasm32"))]
/// WebSocket live connection and messaging system.
pub mod ws;

#[cfg(all(not(target_arch = "wasm32"), feature = "orm"))]
#[macro_export]
/// Standard migration and seeding bootstrap macro for Rullst.
macro_rules! artisan {
    ($migrations:expr) => {
        let _ = $crate::artisan::check_and_run_artisan($migrations, vec![]).await;
    };
    ($migrations:expr, $seeders:expr) => {
        let _ = $crate::artisan::check_and_run_artisan($migrations, $seeders).await;
    };
}

// Re-export procedural macros
pub use rullst_macros::{html, memoize};

// Re-export core structs for public consumption
#[cfg(not(target_arch = "wasm32"))]
pub use routing::Router;

#[cfg(not(target_arch = "wasm32"))]
pub use server::{Server, ServerError};

// Re-export rullst-orm for applications using the ORM feature.
#[cfg(all(not(target_arch = "wasm32"), feature = "orm"))]
pub use rullst_orm::{Orm, RullstModel};

// Re-export Configuration types
pub use config::{AppConfig, DatabaseConfig, RullstConfig, SecurityConfig};

// Re-export HTTP primitives for convenience
#[cfg(not(target_arch = "wasm32"))]
pub use axum::http;

// Re-export axum response types for convenience
#[cfg(not(target_arch = "wasm32"))]
/// Standard HTTP response types and helpers.
pub mod response {
    pub use axum::response::{Html, IntoResponse, Redirect, Response};
}

/// Standard HTTP request extractors for route handlers.
#[cfg(not(target_arch = "wasm32"))]
pub mod extract {
    pub use axum::extract::{
        ConnectInfo, Extension, Form, FromRequest, FromRequestParts, Json, Path, Query, Request,
        State, WebSocketUpgrade,
    };
}

/// Standard HTTP middleware helpers for route and server layers.
///
/// `map_response` and `map_response_with_state` were added in 13.1.0.
#[cfg(not(target_arch = "wasm32"))]
pub mod middleware {
    pub use axum::middleware::{
        Next, from_fn, from_fn_with_state, map_response, map_response_with_state,
    };
}

/// Request and response bodies: the [`Body`](body::Body) type, the
/// [`Bytes`](body::Bytes) buffer and [`to_bytes`](body::to_bytes), which
/// reads a whole body up to a byte limit (in middleware or tests).
///
/// Added in 13.1.0.
#[cfg(not(target_arch = "wasm32"))]
pub mod body {
    pub use axum::body::{Body, Bytes, to_bytes};
}

// Re-export HTMX primitives for convenience
/// The escaped HTML type returned by `html!`.
#[cfg(not(target_arch = "wasm32"))]
pub use html::Markup;
#[cfg(not(target_arch = "wasm32"))]
pub use htmx::{
    HtmxRequest, HtmxResponse, render_page, render_page_with_head, render_page_with_lang,
};
#[cfg(not(target_arch = "wasm32"))]
pub use lifecycle::{
    ApplicationLifecycle, ApplicationLifecycleError, ApplicationPhase, ReadinessSnapshot,
    apply_lifecycle,
};

// Re-export Milestone 5: Production Utilities
#[cfg(not(target_arch = "wasm32"))]
pub use cache::{Cache, TenantCache};
#[cfg(not(target_arch = "wasm32"))]
pub use di::{Container, DiError, Inject, Injectable};
#[cfg(not(target_arch = "wasm32"))]
pub use queue::{Queue, QueuedJobDetail, Worker, WorkerHandle};
#[cfg(not(target_arch = "wasm32"))]
pub use realtime::{
    BroadcastManager, Channel, RealtimeError, RealtimeMessage, RealtimeSse, RealtimeSseConfig,
    TenantPresence, TenantRealtime,
};
#[cfg(not(target_arch = "wasm32"))]
pub use scheduler::{Scheduler, SchedulerError, SchedulerFailurePolicy, SchedulerHandle};

// Re-export Milestone 6: Enterprise Features
#[cfg(not(target_arch = "wasm32"))]
pub use storage::{
    LocalDriver, ObjectMetadata, Storage, StorageDriver, StorageError, TenantStorage,
};
#[cfg(not(target_arch = "wasm32"))]
pub use uploads::{
    OfflineMockScanner, QuarantinedUpload, ReleasedUpload, ScanVerdict, UploadError, UploadKind,
    UploadPolicy, UploadScanner,
};
#[cfg(not(target_arch = "wasm32"))]
pub use validation::{FieldErrors, Validate, ValidatedForm, ValidatedJson, ValidationError};
#[cfg(not(target_arch = "wasm32"))]
pub use ws::{WebSocket, WsError};

// Re-export Milestone 6 Resilience Features
#[cfg(not(target_arch = "wasm32"))]
pub use production::{ProductionMiddlewareStage, ProductionPreset};
#[cfg(not(target_arch = "wasm32"))]
pub use resilience::{
    RateLimitConfig, RateLimiter, TrafficShield, TrafficShieldConfig, TrafficShieldError,
    backpressure_middleware, rate_limit_middleware,
};
#[cfg(not(target_arch = "wasm32"))]
pub use security::{
    SecurityBaselineError, apply_security_baseline, apply_security_baseline_shared,
};

#[cfg(not(target_arch = "wasm32"))]
pub use async_trait::async_trait;
#[cfg(all(not(target_arch = "wasm32"), feature = "orm"))]
pub use feature::DbFeatureDriver;
#[cfg(not(target_arch = "wasm32"))]
pub use feature::{
    EnvFeatureDriver, FeatureDriver, FeatureManager, MemoryFeatureDriver, TomlFeatureDriver,
};
#[cfg(not(target_arch = "wasm32"))]
pub use multitenant::{TenantConfig, TenantLayer, TenantService, TenantStrategy, tenant_layer};

#[cfg(not(target_arch = "wasm32"))]
pub use testing::{TestApp, TestRequestBuilder, TestResponse};

// ─────────── Dependency Shielding cascades (Roadmap Milestone 8) ────────────────────

#[cfg(not(target_arch = "wasm32"))]
/// Internal asynchronous runtime wrappers.
pub mod runtime {
    pub use async_trait::async_trait;
    pub use tokio::{main, spawn, task, time};
}

/// Web server engine re-exports (Axum, Tower, Tower-HTTP).
pub mod web {
    #[cfg(not(target_arch = "wasm32"))]
    pub use axum;
    #[cfg(not(target_arch = "wasm32"))]
    pub use tower;
    #[cfg(not(target_arch = "wasm32"))]
    pub use tower_http;
}

/// Re-exported underlying asynchronous engine (Tokio).
pub mod async_runtime {
    #[cfg(not(target_arch = "wasm32"))]
    pub use tokio;
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod boundary_reexports_tests {
    #[test]
    fn extract_and_middleware_reexports_resolve() {
        fn assert_from_request<T: crate::extract::FromRequest<()>>() {}
        fn assert_from_request_parts<T: crate::extract::FromRequestParts<()>>() {}

        assert_from_request::<crate::extract::Request>();
        assert_from_request::<crate::extract::Form<()>>();
        assert_from_request::<crate::extract::Json<()>>();
        assert_from_request_parts::<crate::extract::ConnectInfo<std::net::SocketAddr>>();
        assert_from_request_parts::<crate::extract::Extension<()>>();
        assert_from_request_parts::<crate::extract::Path<String>>();
        assert_from_request_parts::<crate::extract::Query<()>>();
        assert_from_request_parts::<crate::extract::State<()>>();
        assert_from_request_parts::<crate::extract::WebSocketUpgrade>();

        async fn noop_mw(
            req: crate::extract::Request,
            next: crate::middleware::Next,
        ) -> crate::response::Response {
            next.run(req).await
        }
        async fn noop_state_mw(
            _state: crate::extract::State<()>,
            req: crate::extract::Request,
            next: crate::middleware::Next,
        ) -> crate::response::Response {
            next.run(req).await
        }

        let _router: axum::Router = axum::Router::new()
            .layer(crate::middleware::from_fn(noop_mw))
            .layer(crate::middleware::from_fn_with_state((), noop_state_mw));
    }
}
