//! Database Artisan CLI execution and developer Studio dashboard server.

// Its public items are re-exported below.
pub(crate) mod backup;
pub(crate) mod runner;
pub(crate) mod studio_server;
pub(crate) mod studio_views;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod backup_tests;
#[cfg(test)]
mod dotenv_tests;
#[cfg(test)]
mod tests;

pub use runner::*;
