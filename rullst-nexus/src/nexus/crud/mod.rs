//! Auto-generated CRUD admin panel routes, HTML views, and query builders.

pub mod batch;
mod dialect;
mod form;
pub mod handlers;
mod input;
mod key;
mod masked;
mod mutation;
pub mod proofs;
pub mod query;
pub mod views;

pub(crate) use masked::provide_masking;

pub use batch::*;
pub use handlers::*;
pub use query::*;
pub use views::*;
