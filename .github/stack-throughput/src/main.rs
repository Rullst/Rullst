//! The application of `.github/check-stack-throughput.py`.
//!
//! `STACK=generated` (the default) serves the router as a generated
//! application does: `Server::new(router()).run(port)`, so
//! `RULLST_ENV=production` adds the production baseline and the access log.
//! `STACK=minimal` and `STACK=layer:<name>` serve individual layers through
//! `axum::serve` for layer-by-layer isolation measurement.

use rullst::Server;
use rullst_stack_throughput::{build_stack_router, generated};

#[rullst::runtime::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let port = std::env::var("PORT")
        .ok()
        .and_then(|port| port.parse().ok())
        .unwrap_or(8080_u16);
    let stack = std::env::var("STACK").unwrap_or_else(|_| "generated".to_string());
    if stack == "minimal" || stack.starts_with("layer:") {
        let app = build_stack_router(&stack)?;
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
        rullst::web::axum::serve(listener, app).await?;
    } else {
        Server::new(generated()).run(port).await?;
    }
    Ok(())
}
