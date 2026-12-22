use std::fmt::Display;

#[cfg(any(
    feature = "strict-postgres",
    feature = "strict-mysql",
    feature = "strict-sqlite"
))]
pub mod json_columns;
pub mod migrations;
pub mod pool_liveness;

const REQUIRE_CONTAINERS_ENV: &str = "RULLST_REQUIRE_TESTCONTAINERS";

#[allow(dead_code)]
#[track_caller]
pub fn handle_container_start_error(backend: &str, error: impl Display) {
    let required = std::env::var(REQUIRE_CONTAINERS_ENV)
        .ok()
        .is_some_and(|value| {
            matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes"
            )
        });

    if required {
        panic!(
            "{backend} testcontainer is required by {REQUIRE_CONTAINERS_ENV}, but startup failed: {error}"
        );
    }

    eprintln!(
        "Skipping {backend} matrix test because Docker is unavailable; set {REQUIRE_CONTAINERS_ENV}=true to make this fatal: {error}"
    );
}

#[allow(dead_code)]
pub async fn exercise_outbox() {
    use rullst_orm::{Error, Orm, Outbox};
    use serde_json::json;

    Outbox::install()
        .await
        .expect("outbox DDL should install on the active backend");
    let (inserted, duplicate) = Orm::transaction(|_| {
        Box::pin(async {
            let inserted = Outbox::enqueue(
                "matrix-stream",
                "matrix-event",
                "matrix.created",
                &json!({"matrix": true}),
            )
            .await?;
            let duplicate = Outbox::enqueue(
                "matrix-stream",
                "matrix-event",
                "matrix.created",
                &json!({"matrix": true}),
            )
            .await?;
            Ok::<_, Error>((inserted, duplicate))
        })
    })
    .await
    .expect("outbox enqueue should commit atomically");
    assert!(inserted.inserted);
    assert!(!duplicate.inserted);
    assert_eq!(inserted.id, duplicate.id);

    let rollback = Orm::transaction(|_| {
        Box::pin(async {
            Outbox::enqueue(
                "matrix-rollback",
                "rolled-back-event",
                "matrix.created",
                &json!({"matrix": false}),
            )
            .await?;
            Err::<(), Error>(Error::Validation("force rollback".to_string()))
        })
    })
    .await;
    assert!(rollback.is_err());
    assert!(
        Outbox::claim_next("matrix-rollback", "matrix-worker", 30, 2)
            .await
            .expect("rolled-back stream query should succeed")
            .is_none()
    );

    let claimed = Outbox::claim_next("matrix-stream", "matrix-worker", 30, 2)
        .await
        .expect("outbox claim should execute")
        .expect("committed outbox event should be claimable");
    assert_eq!(claimed.attempts, 1);
    assert!(
        Outbox::acknowledge(claimed.id, &claimed.claim_key)
            .await
            .expect("outbox acknowledgement should execute")
    );
    assert!(
        Outbox::claim_next("matrix-stream", "matrix-worker", 30, 2)
            .await
            .expect("delivered stream query should succeed")
            .is_none()
    );

    // A failed delivery returns to the stream until its attempts run out.
    Orm::transaction(|_| {
        Box::pin(async {
            Outbox::enqueue(
                "matrix-retry",
                "order-retry",
                "matrix.retry",
                &json!({"retry": true}),
            )
            .await
            .map(|_| ())
        })
    })
    .await
    .expect("retry event should enqueue");
    let first = Outbox::claim_next("matrix-retry", "matrix-worker", 30, 2)
        .await
        .expect("retry claim should execute")
        .expect("retry event should be claimable");
    assert!(
        Outbox::fail(first.id, &first.claim_key, "temporary outage", 2, 0)
            .await
            .expect("outbox failure should execute")
    );
    let second = Outbox::claim_next("matrix-retry", "matrix-worker", 30, 2)
        .await
        .expect("retried claim should execute")
        .expect("a failed event with attempts left is claimable again");
    assert_eq!(second.attempts, 2);
    assert!(
        Outbox::fail(second.id, &second.claim_key, "still down", 2, 0)
            .await
            .expect("final outbox failure should execute")
    );
    assert!(
        Outbox::claim_next("matrix-retry", "matrix-worker", 30, 2)
            .await
            .expect("dead-letter stream query should succeed")
            .is_none()
    );

    // Streams and event keys are case-sensitive on every backend, including
    // MySQL/MariaDB whose default collations fold case.
    let (lower, upper) = Orm::transaction(|_| {
        Box::pin(async {
            let lower = Outbox::enqueue(
                "matrix-case",
                "order:aB3x:created",
                "matrix.created",
                &json!({"id": "aB3x"}),
            )
            .await?;
            let upper = Outbox::enqueue(
                "matrix-case",
                "order:Ab3X:created",
                "matrix.created",
                &json!({"id": "Ab3X"}),
            )
            .await?;
            Ok::<_, Error>((lower, upper))
        })
    })
    .await
    .expect("keys that differ only in case should both enqueue");
    assert!(lower.inserted && upper.inserted);
    assert_ne!(lower.id, upper.id);
    assert!(
        Outbox::claim_next("MATRIX-CASE", "matrix-worker", 30, 2)
            .await
            .expect("case-distinct stream query should succeed")
            .is_none()
    );
    Outbox::install()
        .await
        .expect("reinstalling the outbox should be idempotent");
    exercise_outbox_snapshot_reuse().await;
}

/// Sixteen workers claim and acknowledge 1,500 events concurrently. On
/// MySQL/MariaDB InnoDB picks some of these transactions as deadlock victims
/// (1213): without a retry, hundreds of claims and acknowledgements fail per
/// run. `claim_next`, `acknowledge` and `fail` retry them, so at most a few
/// still fail (one acknowledgement per run locally), and every event is
/// claimed exactly once.
#[allow(dead_code)]
pub async fn exercise_concurrent_outbox_claims() {
    use rullst_orm::{Orm, Outbox};
    use std::collections::HashSet;

    const EVENTS: usize = 1_500;
    const WORKERS: usize = 16;
    let stream = "matrix-concurrent";
    // Rows of an earlier run against the same database would collide with
    // the fixture's event keys.
    sqlx::query("DELETE FROM rullst_outbox WHERE stream = 'matrix-concurrent'")
        .execute(Orm::pool().expect("ORM pool"))
        .await
        .expect("clear the concurrent claim fixture");
    for batch in 0..EVENTS / 500 {
        let rows = (0..500)
            .map(|row| {
                format!(
                    "('{stream}', 'event-{}', 'matrix.concurrent', '{{}}', 'pending', 0, '', '', 0, '', 1, 1, 't')",
                    batch * 500 + row
                )
            })
            .collect::<Vec<_>>()
            .join(", ");
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "INSERT INTO rullst_outbox (stream, event_key, event_kind, payload_json, status, attempts, claimed_by, claim_key, claim_expires_at_epoch, last_error, available_at_epoch, created_at_epoch, insert_token) VALUES {rows}"
        )))
        .execute(Orm::pool().expect("ORM pool"))
        .await
        .expect("insert the concurrent claim fixture");
    }

    let workers = (0..WORKERS)
        .map(|worker| {
            tokio::spawn(async move {
                let worker_id = format!("worker-{worker}");
                let (mut claimed, mut errors) = (Vec::new(), 0_usize);
                loop {
                    match Outbox::claim_next(stream, worker_id.as_str(), 60, 5).await {
                        Ok(Some(event)) => {
                            claimed.push(event.id);
                            if let Err(error) =
                                Outbox::acknowledge(event.id, &event.claim_key).await
                            {
                                eprintln!("acknowledge failed: {error}");
                                errors += 1;
                            }
                        }
                        Ok(None) => break,
                        Err(error) => {
                            eprintln!("claim failed: {error}");
                            errors += 1;
                        }
                    }
                }
                (claimed, errors)
            })
        })
        .collect::<Vec<_>>();
    let (mut ids, mut errors) = (Vec::new(), 0);
    for worker in workers {
        let (claimed, failed) = worker.await.expect("claim worker");
        ids.extend(claimed);
        errors += failed;
    }
    // A worker stops at its first empty claim, which rows other workers hold
    // can cause; drain what is left.
    while let Some(event) = Outbox::claim_next(stream, "worker-last", 60, 5)
        .await
        .expect("drain the remaining claims")
    {
        ids.push(event.id);
    }
    assert!(errors <= 15, "{errors} claims or acknowledgements failed");
    let unique = ids.iter().copied().collect::<HashSet<_>>();
    assert_eq!(ids.len(), EVENTS, "every event is claimed once");
    assert_eq!(unique.len(), EVENTS);
}

/// A transaction whose read snapshot predates a concurrently committed
/// enqueue of the same key reuses that event (InnoDB REPEATABLE READ would
/// otherwise hide the row from a plain SELECT).
///
/// The scenario needs a server that commits another transaction's write while
/// this one keeps its read snapshot open. SQLite serializes writers against
/// open readers instead: the shared-cache `sqlite::memory:` pool makes the
/// other connection's INSERT wait for `late` to finish, which it never would,
/// so SQLite skips it. The timeout turns any such self-deadlock into a failure.
#[allow(dead_code)]
async fn exercise_outbox_snapshot_reuse() {
    use rullst_orm::{Error, Orm, Outbox};
    use serde_json::json;

    if Orm::driver().expect("initialized driver") == "sqlite" {
        return;
    }
    let scenario = async {
        let payload = json!({"snapshot": true});
        let mut late = Orm::begin_transaction()
            .await
            .expect("begin the late transaction");
        let _: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM rullst_outbox")
            .fetch_one(&mut *late)
            .await
            .expect("establish the late transaction's read snapshot");
        let committed_payload = payload.clone();
        let committed = Orm::transaction(move |_| {
            Box::pin(async move {
                Outbox::enqueue(
                    "matrix-snapshot",
                    "snapshot-event",
                    "matrix.created",
                    &committed_payload,
                )
                .await
            })
        })
        .await
        .expect("the first enqueue commits");
        assert!(committed.inserted);

        let reused = Outbox::enqueue_with_tx(
            &mut late,
            "matrix-snapshot",
            "snapshot-event",
            "matrix.created",
            &payload,
        )
        .await
        .unwrap_or_else(|error: Error| panic!("the committed key must be reused: {error}"));
        assert!(!reused.inserted);
        assert_eq!(reused.id, committed.id);
        late.commit().await.expect("commit the late transaction");
    };
    tokio::time::timeout(std::time::Duration::from_secs(60), scenario)
        .await
        .expect("the outbox snapshot scenario must not wait on its own open transaction");
}

/// Audit payloads larger than MySQL/MariaDB's 64 KiB `TEXT` are stored
/// intact, both as values and as a revision's restore patch.
#[allow(dead_code)]
pub async fn exercise_large_audit_payload() {
    use rullst_orm::Orm;
    use rullst_orm::audit::{
        AuditContext, create_audit_table, log_audit, log_audit_diff, with_audit_context,
    };
    use serde_json::json;

    create_audit_table()
        .await
        .expect("audit table should be created or upgraded");
    let created = json!({"body": "a".repeat(70_000)}).to_string();
    let before = json!({"body": "b".repeat(40_000)}).to_string();
    let after = json!({"body": "c".repeat(40_000)}).to_string();
    let context = AuditContext::system("large-audit-matrix").expect("valid audit context");
    with_audit_context(context, async {
        log_audit("large_payloads", 1, "created", None, Some(created)).await?;
        log_audit_diff("large_payloads", 1, "updated", &before, &after).await
    })
    .await
    .expect("large audit payloads should be stored");

    let sql = if Orm::driver().expect("driver") == "postgres" {
        "SELECT new_values, restore_patch FROM rullst_audits WHERE model_type = $1 ORDER BY id"
    } else {
        "SELECT new_values, restore_patch FROM rullst_audits WHERE model_type = ? ORDER BY id"
    };
    let rows: Vec<(Option<String>, Option<String>)> = sqlx::query_as(sql)
        .bind("large_payloads")
        .fetch_all(Orm::pool().expect("pool"))
        .await
        .expect("read large audit rows");
    assert_eq!(rows.len(), 2);
    let created: serde_json::Value =
        serde_json::from_str(rows[0].0.as_deref().expect("created values"))
            .expect("created values stay valid JSON");
    assert_eq!(created["body"].as_str().map(str::len), Some(70_000));
    let patch = rows[1].1.as_deref().expect("update restore patch");
    assert!(patch.len() > 80_000, "restore patch length {}", patch.len());
    serde_json::from_str::<serde_json::Value>(patch).expect("restore patch stays valid JSON");
}
