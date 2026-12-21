mod alter;
pub mod blueprint;
pub mod column;
mod column_types;
mod constraints;
mod ddl;
mod enums;
pub mod join;
pub mod migration;
mod migration_lock;
mod sail;
pub mod schema_builder;
pub mod validation;

#[cfg(test)]
mod column_type_tests;
#[cfg(test)]
mod ddl_tests;
#[cfg(test)]
mod tests;

pub use blueprint::Blueprint;
pub use column::{Column, ColumnDefault};
pub use constraints::{Check, ForeignKey, ForeignKeyAction, Index, MAX_CHECK_EXPRESSION_BYTES};
pub use enums::{DatabaseEnum, MAX_DATABASE_ENUM_LABEL_BYTES, MAX_DATABASE_ENUM_VARIANTS};
pub use join::JoinClause;
pub use migration::{Migration, run_artisan, run_artisan_with_args};
pub use schema_builder::Schema;
pub use validation::{ALLOWED_OPERATORS, validate_identifier, validate_table_name};

pub trait SubqueryBuilder {
    fn to_sql(&self) -> String;
    fn bindings(&self) -> &Vec<crate::RullstValue>;

    fn ordered_bindings(&self) -> Vec<crate::RullstValue> {
        self.bindings().clone()
    }

    /// Carries validation failures into a containing query before SQL executes.
    /// Custom builders are responsible for validating their own SQL contract.
    fn validation_error(&self) -> Option<crate::Error> {
        None
    }
}

// State behind the setters and getters below.
pub(crate) static QUERY_LOGGING: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
pub(crate) static MAX_QUERY_LIMIT: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(1000);
pub(crate) static QUERY_TIMEOUT_SECS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(30);
static SINGLE_STATEMENT_SAVE: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

pub fn enable_query_log() {
    QUERY_LOGGING.store(true, std::sync::atomic::Ordering::SeqCst);
}

pub fn disable_query_log() {
    QUERY_LOGGING.store(false, std::sync::atomic::Ordering::SeqCst);
}

pub fn is_query_log_enabled() -> bool {
    QUERY_LOGGING.load(std::sync::atomic::Ordering::SeqCst)
}

pub fn set_max_query_limit(limit: usize) {
    MAX_QUERY_LIMIT.store(limit, std::sync::atomic::Ordering::SeqCst);
}

pub fn get_max_query_limit() -> Option<usize> {
    let limit = MAX_QUERY_LIMIT.load(std::sync::atomic::Ordering::SeqCst);
    if limit == 0 { None } else { Some(limit) }
}

pub fn set_query_timeout(secs: u64) {
    QUERY_TIMEOUT_SECS.store(secs, std::sync::atomic::Ordering::SeqCst);
}

pub fn get_query_timeout() -> Option<std::time::Duration> {
    let secs = QUERY_TIMEOUT_SECS.load(std::sync::atomic::Ordering::SeqCst);
    if secs == 0 {
        None
    } else {
        Some(std::time::Duration::from_secs(secs))
    }
}

/// Allows a direct `save()` that sends one statement to run it without
/// `BEGIN`/`COMMIT`; see [`crate::Orm::set_single_statement_save`]. Off by
/// default. Added in 13.1.0-rc.2.
pub fn set_single_statement_save(enabled: bool) {
    SINGLE_STATEMENT_SAVE.store(enabled, std::sync::atomic::Ordering::SeqCst);
}

/// Whether [`set_single_statement_save`] allowed the single-statement save.
/// The save still needs the query timeout off and a model and save that
/// qualify. Added in 13.1.0-rc.2.
pub fn is_single_statement_save_enabled() -> bool {
    SINGLE_STATEMENT_SAVE.load(std::sync::atomic::Ordering::SeqCst)
}
