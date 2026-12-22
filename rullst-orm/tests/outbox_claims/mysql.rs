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

    one_claim_moves_a_long_backlog().await;
    a_row_that_changed_since_it_was_listed_is_not_dead_lettered().await;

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

/// More exhausted rows than one read lists and one statement moves.
async fn one_claim_moves_a_long_backlog() {
    let pool = Orm::pool().expect("ORM pool");
    for batch in 0..30 {
        let rows = (0..1_000)
            .map(|row| format!("('long', 'e{batch}-{row}', 'k', '{{}}', 'pending', 5, '', '', 0, '', 1, 1, 't')"))
            .collect::<Vec<_>>()
            .join(", ");
        insert(&rows).await;
    }
    insert("('long', 'free', 'k', '{}', 'pending', 0, '', '', 0, '', 1, 1, 't')").await;
    let event = Outbox::claim_next("long", "worker", 30, 5)
        .await
        .expect("claim")
        .expect("the free row");
    assert_eq!((event.event_key.as_str(), event.attempts), ("free", 1));
    let (dead,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM rullst_outbox WHERE stream = 'long' AND status = 'dead_letter'",
    )
    .fetch_one(pool)
    .await
    .expect("count dead letters");
    assert_eq!(dead, 30_000);
    clear("long").await;
}

/// The dead-letter statement checks each listed row again under its lock:
/// one whose attempts were reset and one that has a live lease by then stay.
async fn a_row_that_changed_since_it_was_listed_is_not_dead_lettered() {
    let pool = Orm::pool().expect("ORM pool");
    insert(
        "('window', 'first', 'k', '{}', 'pending', 5, '', '', 0, '', 1, 1, 't'), \
         ('window', 'reset', 'k', '{}', 'pending', 5, '', '', 0, '', 1, 1, 't'), \
         ('window', 'leased', 'k', '{}', 'processing', 5, 'old', 'old', 5, '', 1, 1, 't')",
    )
    .await;
    let ids: Vec<i64> =
        sqlx::query_scalar("SELECT id FROM rullst_outbox WHERE stream = 'window' ORDER BY id")
            .fetch_all(pool)
            .await
            .expect("read the ids");
    let mut holder = pool.begin().await.expect("begin the holder");
    sqlx::query("SELECT id FROM rullst_outbox WHERE id = ? FOR UPDATE")
        .bind(ids[0])
        .execute(&mut *holder)
        .await
        .expect("lock the first row");
    // The claim lists all three rows, then waits for the first one.
    let claim = tokio::spawn(Outbox::claim_next("window", "worker", 30, 5));
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    assert!(!claim.is_finished(), "the claim waits for the first row");
    for (set, id) in [
        ("attempts = 0, available_at_epoch = 99999999999", ids[1]),
        (
            "claim_key = 'live', claim_expires_at_epoch = 99999999999",
            ids[2],
        ),
    ] {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "UPDATE rullst_outbox SET {set} WHERE id = {id}"
        )))
        .execute(pool)
        .await
        .expect("change a listed row");
    }
    holder.rollback().await.expect("release the first row");
    assert!(claim.await.expect("join").expect("claim").is_none());
    let rows: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT event_key, status, claim_key FROM rullst_outbox WHERE stream = 'window' ORDER BY id",
    )
    .fetch_all(pool)
    .await
    .expect("read the rows");
    let rows: Vec<_> = rows
        .iter()
        .map(|(key, status, claim)| (key.as_str(), status.as_str(), claim.as_str()))
        .collect();
    assert_eq!(
        rows,
        [
            ("first", "dead_letter", ""),
            ("reset", "pending", ""),
            ("leased", "processing", "live"),
        ]
    );
    clear("window").await;
}

async fn clear(stream: &str) {
    sqlx::query("DELETE FROM rullst_outbox WHERE stream = ?")
        .bind(stream)
        .execute(Orm::pool().expect("ORM pool"))
        .await
        .expect("clear the stream");
}

async fn insert(rows: &str) {
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "INSERT INTO rullst_outbox (stream, event_key, event_kind, payload_json, status, attempts, claimed_by, claim_key, claim_expires_at_epoch, last_error, available_at_epoch, created_at_epoch, insert_token) VALUES {rows}"
    )))
    .execute(Orm::pool().expect("ORM pool"))
    .await
    .expect("insert outbox rows");
}
