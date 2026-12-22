//! The outbox claim contract on MySQL and MariaDB, run by their matrix tests.

#[path = "scenario.rs"]
mod scenario;

use rullst_orm::{Orm, Outbox};
use std::time::Duration;

/// Replaces the outbox table.
pub async fn exercise() {
    let pool = Orm::pool().expect("ORM pool");
    sqlx::query("DROP TABLE rullst_outbox")
        .execute(pool)
        .await
        .expect("drop the outbox table");
    scenario::claim_contract(
        "SELECT COUNT(DISTINCT INDEX_NAME) FROM information_schema.STATISTICS WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = 'rullst_outbox' AND INDEX_NAME IN ('rullst_outbox_claim_idx', 'rullst_outbox_attempts_idx')",
    )
    .await;

    a_long_sweep_does_not_use_up_the_lease().await;

    // Rows another transaction holds are skipped, not waited for, also when
    // they are more than one read of the candidates lists.
    let rows = (0..200)
        .map(|row| {
            format!("('locked', 'e{row}', 'k', '{{}}', 'pending', 0, '', '', 0, '', 1, 1, 't')")
        })
        .collect::<Vec<_>>()
        .join(", ");
    insert(&rows).await;
    let mut holder = pool.begin().await.expect("begin the holder");
    let locked: Vec<i64> = sqlx::query_scalar(
        "SELECT id FROM rullst_outbox FORCE INDEX (PRIMARY) WHERE stream = 'locked' ORDER BY id LIMIT 199 FOR UPDATE",
    )
    .fetch_all(&mut *holder)
    .await
    .expect("lock all rows but the last");
    assert_eq!(locked.len(), 199);
    let claim = || async {
        tokio::time::timeout(
            Duration::from_secs(10),
            Outbox::claim_next("locked", "worker", 30, 5),
        )
        .await
        .expect("a claim does not wait for a locked row")
        .expect("claim")
    };
    let last = claim().await.expect("the unlocked row is claimed");
    assert_eq!(last.event_key, "e199");
    assert!(claim().await.is_none(), "every other row is locked");
    holder.rollback().await.expect("release the rows");
    assert_eq!(claim().await.expect("the lowest id").id, locked[0]);
}

/// The lease starts when the row is claimed, not before the exhausted rows
/// are dead-lettered, which takes longer than this lease.
async fn a_long_sweep_does_not_use_up_the_lease() {
    let pool = Orm::pool().expect("ORM pool");
    for batch in 0..30 {
        let rows = (0..1_000)
            .map(|row| format!("('long', 'e{batch}-{row}', 'k', '{{}}', 'pending', 5, '', '', 0, '', 1, 1, 't')"))
            .collect::<Vec<_>>()
            .join(", ");
        insert(&rows).await;
    }
    insert("('long', 'free', 'k', '{}', 'pending', 0, '', '', 0, '', 1, 1, 't')").await;
    let event = Outbox::claim_next("long", "worker", 1, 5)
        .await
        .expect("claim")
        .expect("the free row");
    assert_eq!((event.event_key.as_str(), event.attempts), ("free", 1));
    let left = event.claim_expires_at_epoch - unix_now();
    assert!(left >= 0, "the lease ended {} s ago", -left);
    let (dead,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM rullst_outbox WHERE stream = 'long' AND status = 'dead_letter'",
    )
    .fetch_one(pool)
    .await
    .expect("count dead letters");
    assert_eq!(dead, 30_000);
    sqlx::query("DELETE FROM rullst_outbox WHERE stream = 'long'")
        .execute(pool)
        .await
        .expect("clear the long stream");
}

async fn insert(rows: &str) {
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "INSERT INTO rullst_outbox (stream, event_key, event_kind, payload_json, status, attempts, claimed_by, claim_key, claim_expires_at_epoch, last_error, available_at_epoch, created_at_epoch, insert_token) VALUES {rows}"
    )))
    .execute(Orm::pool().expect("ORM pool"))
    .await
    .expect("insert outbox rows");
}

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("test clock must follow Unix epoch")
        .as_secs() as i64
}
