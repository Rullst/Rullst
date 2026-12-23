//! Edit forms under Core's response masking, on SQLite. The scenarios are in
//! `sql_matrix/masked.rs` and `masked_values.rs`, which the Docker matrix also
//! runs.
#![cfg(not(any(feature = "strict-postgres", feature = "strict-mysql")))]

#[path = "sql_matrix/masked.rs"]
mod masked;
#[path = "sql_matrix/masked_values.rs"]
mod masked_values;
mod support;

use rullst_orm::{Orm, RullstPool};
use std::sync::LazyLock;
use tokio::{runtime::Runtime, sync::OnceCell};

/// One runtime for the whole file: the ORM pool is process-wide.
static RUNTIME: LazyLock<Runtime> = LazyLock::new(|| Runtime::new().expect("runtime"));

async fn pool() -> &'static RullstPool {
    static READY: OnceCell<()> = OnceCell::const_new();
    READY
        .get_or_init(|| async {
            Orm::init_with_options("sqlite::memory:", 1, 10)
                .await
                .expect("isolated single-connection database");
            let pool = Orm::try_pool().expect("pool");
            masked::create_tables(pool).await;
            masked_values::create_table(pool).await;
        })
        .await;
    Orm::try_pool().expect("initialized test pool")
}

#[test]
fn a_form_saved_as_rendered_keeps_every_stored_value() {
    RUNTIME.block_on(async {
        masked::a_form_saved_as_rendered_keeps_every_stored_value(pool().await).await
    });
}

#[test]
fn a_masked_number_becomes_neither_null_nor_zero() {
    RUNTIME.block_on(async {
        masked::a_masked_number_becomes_neither_null_nor_zero(pool().await).await
    });
}

#[test]
fn a_changed_value_that_still_holds_masked_text_is_refused() {
    RUNTIME.block_on(async {
        masked::a_changed_value_that_still_holds_masked_text_is_refused(pool().await).await
    });
}

#[test]
fn full_new_values_and_cleared_fields_are_saved_while_masking() {
    RUNTIME.block_on(async {
        masked::full_new_values_and_cleared_fields_are_saved_while_masking(pool().await).await
    });
}

#[test]
fn protected_and_repeated_fields_are_still_refused() {
    RUNTIME.block_on(async {
        masked::protected_and_repeated_fields_are_still_refused(pool().await).await
    });
}

#[test]
fn another_tenants_record_is_not_found() {
    RUNTIME.block_on(async { masked::another_tenants_record_is_not_found(pool().await).await });
}

#[test]
fn asterisks_are_ordinary_text_without_masking() {
    RUNTIME.block_on(async {
        masked::asterisks_are_ordinary_text_without_masking(pool().await).await
    });
}

#[test]
fn a_masked_record_key_never_reaches_another_record() {
    RUNTIME.block_on(async {
        masked::a_masked_record_key_never_reaches_another_record(pool().await).await
    });
}

#[test]
fn partly_edited_single_line_values_are_refused() {
    RUNTIME.block_on(async {
        masked_values::partly_edited_single_line_values_are_refused(pool().await).await
    });
}

#[test]
fn asterisks_beside_a_masked_value_are_ordinary_text() {
    RUNTIME.block_on(async {
        masked_values::asterisks_beside_a_masked_value_are_ordinary_text(pool().await).await
    });
}

#[test]
fn a_stored_literal_does_not_stand_in_for_a_masked_address() {
    RUNTIME.block_on(async {
        masked_values::a_stored_literal_does_not_stand_in_for_a_masked_address(pool().await).await
    });
}

#[test]
fn a_new_record_with_masked_text_is_refused() {
    RUNTIME.block_on(async {
        masked_values::a_new_record_with_masked_text_is_refused(pool().await).await
    });
}

#[test]
fn masked_options_are_kept_only_when_they_name_the_stored_one() {
    RUNTIME.block_on(async {
        masked_values::masked_options_are_kept_only_when_they_name_the_stored_one(pool().await)
            .await
    });
}
