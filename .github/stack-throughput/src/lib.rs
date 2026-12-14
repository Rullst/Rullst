//! Shared router and per-layer middleware builders for stack throughput and
//! allocation profiling in `.github/check-stack-throughput.py`.

use rullst::config::{Environment, SecurityConfig};
use rullst::server::Json;
use rullst::web::axum;
use rullst::{Markup, Router, html, routes};
use serde::Serialize;

#[derive(Serialize)]
struct Message {
    message: &'static str,
}

async fn text() -> &'static str {
    "Hello World"
}

async fn json() -> Json<Message> {
    Json(Message {
        message: "Hello World",
    })
}

async fn page() -> Markup {
    let name = "World";
    html! {
        <!DOCTYPE html>
        <html><head><title>Benchmark</title></head><body><h1>Hello {name}</h1></body></html>
    }
}

/// Core routes matching `Rullst/Benchmarks` (`/text`, `/json`, `/html`).
pub fn routes() -> Router {
    routes![
        get("/text" => text),
        get("/json" => json),
        get("/html" => page),
    ]
}

/// The router of the generated `src/lib.rs`.
pub fn generated() -> Router {
    routes().merge_axum(rullst::health::health_router())
}

/// Builds a router for an individual middleware layer or the minimal/baseline stack.
pub fn build_stack_router(stack: &str) -> Result<axum::Router, Box<dyn std::error::Error>> {
    let security = SecurityConfig::default();
    let app = routes().into_axum();
    let router = match stack {
        "minimal" => app,
        "layer:headers" => app
            .layer(axum::middleware::from_fn(
                rullst::security::headers_middleware,
            ))
            .layer(axum::Extension(security))
            .layer(axum::Extension(Environment::Production)),
        "layer:waf" => app
            .layer(axum::middleware::from_fn(rullst::security::waf_middleware))
            .layer(axum::Extension(security))
            .layer(axum::Extension(Environment::Production)),
        "layer:csrf" => app
            .layer(axum::middleware::from_fn(rullst::security::csrf_middleware))
            .layer(axum::Extension(security))
            .layer(axum::Extension(Environment::Production)),
        "layer:baseline" => {
            rullst::security::apply_security_baseline(app, security, Environment::Production)?
        }
        "layer:baseline-shared" => rullst::security::apply_security_baseline_shared(
            app,
            std::sync::Arc::new(security),
            Environment::Production,
        )?,
        other => return Err(format!("unknown stack `{other}`").into()),
    };
    Ok(router)
}
