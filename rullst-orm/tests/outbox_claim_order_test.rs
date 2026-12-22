//! The outbox claim contract on SQLite.
#![cfg(not(any(
    feature = "strict-postgres",
    feature = "strict-mysql",
    feature = "strict-sqlite"
)))]
#![allow(clippy::expect_used, clippy::unwrap_used)]

#[path = "outbox_claims/scenario.rs"]
mod scenario;

#[tokio::test]
async fn claims_keep_their_order_and_dead_letter_eagerly() {
    let database_path = std::env::temp_dir().join(format!(
        "rullst-outbox-claim-order-{}-{}.db",
        std::process::id(),
        rand::random::<u64>()
    ));
    rullst_orm::Orm::init(&format!("sqlite:{}?mode=rwc", database_path.display()))
        .await
        .expect("initialize isolated SQLite ORM");
    scenario::claim_contract(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'index' AND name IN ('rullst_outbox_claim_idx', 'rullst_outbox_attempts_idx')",
    )
    .await;
    let _ = std::fs::remove_file(database_path);
}
