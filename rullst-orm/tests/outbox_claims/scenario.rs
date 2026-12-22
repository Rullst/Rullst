//! The outbox claim contract shared by the SQLite, PostgreSQL,
//! MySQL and MariaDB tests: claim order, eager dead-lettering and the claim
//! indexes.

use rullst_orm::{ClaimedOutboxEvent, Error, Orm, Outbox};
use serde_json::json;

const CLAIM_INDEXES: [&str; 2] = ["rullst_outbox_claim_idx", "rullst_outbox_attempts_idx"];

/// Runs the claim contract on an initialized ORM whose database has no
/// outbox table; `index_count_sql` counts the two claim indexes.
pub async fn claim_contract(index_count_sql: &'static str) {
    let index_count = || async {
        let (count,): (i64,) = sqlx::query_as(index_count_sql)
            .fetch_one(Orm::pool().unwrap())
            .await
            .unwrap();
        count
    };
    Outbox::install().await.expect("install outbox");
    assert_eq!(index_count().await, 2, "install adds the claim indexes");
    failure_policies_out_of_bounds_are_refused().await;
    Outbox::install().await.expect("install is idempotent");

    lowest_eligible_id_across_statuses().await;
    exhausted_rows_are_dead_lettered_before_they_are_available().await;
    one_claim_dead_letters_every_exhausted_row().await;
    a_lease_starts_after_the_claim_has_waited().await;

    // A table created before the claim indexes keeps working without them.
    let table = if Orm::driver().unwrap() == "mysql" {
        " ON rullst_outbox"
    } else {
        ""
    };
    for index in CLAIM_INDEXES {
        sqlx::query(sqlx::AssertSqlSafe(format!("DROP INDEX {index}{table}")))
            .execute(Orm::pool().unwrap())
            .await
            .unwrap();
    }
    assert_eq!(index_count().await, 0);
    lowest_eligible_id_across_statuses().await;
    exhausted_rows_are_dead_lettered_before_they_are_available().await;
    one_claim_dead_letters_every_exhausted_row().await;
    Outbox::install()
        .await
        .expect("install adds missing indexes");
    assert_eq!(index_count().await, 2);
}

/// The claim takes the lowest id among available pending rows and rows whose
/// lease expired, skips rows that are not available yet and never returns a
/// delivered row.
///
/// `enqueue` and `fail` stamp rows with the real clock, so each part reads
/// the clock after it enqueues its rows: a row enqueued after `now` was read
/// is not available at `now` once a second has passed.
async fn lowest_eligible_id_across_statuses() {
    let stream = "order-stream";
    for key in ["e1", "e2", "e3", "e4", "e5"] {
        enqueue(stream, key).await;
    }
    let now = unix_now();
    let e1 = claim(stream, now).await.expect("e1");
    let e2 = claim(stream, now).await.expect("e2");
    let e3 = claim(stream, now).await.expect("e3");
    let e4 = claim(stream, now).await.expect("e4");
    assert!(e1.id < e2.id && e2.id < e3.id && e3.id < e4.id);
    assert_eq!(key_of(&e1), "e1");
    // e1 is retried immediately (pending, below the processing e2), e2 keeps
    // its lease, e3 is delivered and e4 is retried an hour from now.
    assert!(
        Outbox::fail(e1.id, &e1.claim_key, "retry", 5, 0)
            .await
            .unwrap()
    );
    assert!(Outbox::acknowledge(e3.id, &e3.claim_key).await.unwrap());
    assert!(
        Outbox::fail(e4.id, &e4.claim_key, "later", 5, 3_600)
            .await
            .unwrap()
    );

    // Before e2's lease expires (at `now + 30`): the pending e1, then e5. e1
    // was failed with the real clock, which is at most 29 s past `now` here.
    let mid = now + 29;
    let again = claim(stream, mid).await.expect("pending e1");
    assert_eq!((key_of(&again), again.attempts), ("e1".to_string(), 2));
    let e5 = claim(stream, mid).await.expect("e5");
    assert_eq!(key_of(&e5), "e5");
    assert!(claim(stream, mid).await.is_none(), "e2 is leased, e4 waits");

    // After the leases expire they are reclaimed in id order; e4 is still
    // not available.
    let later = now + 60;
    let order: Vec<String> = [
        claim(stream, later).await,
        claim(stream, later).await,
        claim(stream, later).await,
    ]
    .iter()
    .map(|event| key_of(event.as_ref().expect("expired lease")))
    .collect();
    assert_eq!(order, ["e1", "e2", "e5"]);
    assert!(claim(stream, later).await.is_none());

    // A lease-expired row below a pending row is claimed first.
    let stream = "expired-first";
    for key in ["q1", "q2"] {
        enqueue(stream, key).await;
    }
    let now = unix_now();
    let later = now + 60;
    let q1 = claim(stream, now).await.expect("q1");
    let first = claim(stream, later).await.expect("expired q1");
    let second = claim(stream, later).await.expect("pending q2");
    assert_eq!(first.id, q1.id);
    assert_eq!(key_of(&second), "q2");

    // A pending row below a lease-expired row is claimed first.
    let stream = "pending-first";
    for key in ["p1", "p2"] {
        enqueue(stream, key).await;
    }
    let now = unix_now();
    let later = now + 60;
    let p1 = claim(stream, now).await.expect("p1");
    let p2 = claim(stream, now).await.expect("p2");
    assert!(
        Outbox::fail(p1.id, &p1.claim_key, "retry", 5, 0)
            .await
            .unwrap()
    );
    let first = claim(stream, later).await.expect("pending p1");
    let second = claim(stream, later).await.expect("expired p2");
    assert_eq!((first.id, second.id), (p1.id, p2.id));
}

/// A claim dead-letters every row of the stream at the attempt limit, pending
/// rows not yet available included, before it picks its candidate.
async fn exhausted_rows_are_dead_lettered_before_they_are_available() {
    let stream = "exhaust-stream";
    enqueue(stream, "x1").await;
    enqueue(stream, "x2").await;
    let now = unix_now();
    let x1 = claim(stream, now).await.expect("x1");
    assert!(
        Outbox::fail(x1.id, &x1.claim_key, "later", 5, 3_600)
            .await
            .unwrap()
    );
    // With a limit of one attempt, x1 (one attempt, pending until an hour from
    // now) is exhausted; x2 has none and is claimed.
    let x2 = Outbox::claim_next_at(stream, "worker", now, 30, 1)
        .await
        .unwrap()
        .expect("x2");
    assert_eq!(key_of(&x2), "x2");
    let (status, last_error): (String, String) = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT status, last_error FROM rullst_outbox WHERE id = {}",
        x1.id
    )))
    .fetch_one(Orm::pool().unwrap())
    .await
    .unwrap();
    assert_eq!(
        (status.as_str(), last_error.as_str()),
        ("dead_letter", "claim attempt limit reached")
    );
    // Other streams are untouched by the sweep.
    let (other,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM rullst_outbox WHERE stream <> 'exhaust-stream' AND status = 'dead_letter'",
    )
    .fetch_one(Orm::pool().unwrap())
    .await
    .unwrap();
    assert_eq!(other, 0);
    sqlx::query("DELETE FROM rullst_outbox")
        .execute(Orm::pool().unwrap())
        .await
        .unwrap();
}

/// One claim dead-letters all exhausted rows, however many, and only those.
async fn one_claim_dead_letters_every_exhausted_row() {
    let pool = Orm::pool().unwrap();
    let rows = (0..300)
        .map(|row| {
            let (status, attempts, expires) = match row % 3 {
                0 => ("pending", 5, 0),
                1 => ("processing", 5, 10),
                // On its last attempt with a live lease: not exhausted yet.
                _ => ("processing", 5, 5_000),
            };
            format!("('sweep', 'e{row}', 'k', '{{}}', '{status}', {attempts}, 'w', 'c', {expires}, '', 9000, 1, 't')")
        })
        .collect::<Vec<_>>()
        .join(", ");
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "INSERT INTO rullst_outbox (stream, event_key, event_kind, payload_json, status, attempts, claimed_by, claim_key, claim_expires_at_epoch, last_error, available_at_epoch, created_at_epoch, insert_token) VALUES {rows}"
    )))
    .execute(pool)
    .await
    .unwrap();
    assert!(claim("sweep", 1_000).await.is_none());
    let counts: Vec<(String, i64)> = sqlx::query_as(
        "SELECT status, COUNT(*) FROM rullst_outbox WHERE stream = 'sweep' GROUP BY status ORDER BY status",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    assert_eq!(
        counts,
        [
            ("dead_letter".to_string(), 200),
            ("processing".to_string(), 100)
        ]
    );
    sqlx::query("DELETE FROM rullst_outbox")
        .execute(pool)
        .await
        .unwrap();
}

/// A claim that waits for a lock before it takes its row still returns the
/// whole lease: here it waits longer than the lease lasts.
async fn a_lease_starts_after_the_claim_has_waited() {
    let pool = Orm::pool().unwrap();
    sqlx::query(
        "INSERT INTO rullst_outbox (stream, event_key, event_kind, payload_json, status, attempts, claimed_by, claim_key, claim_expires_at_epoch, last_error, available_at_epoch, created_at_epoch, insert_token) VALUES ('late', 'exhausted', 'k', '{}', 'pending', 5, '', '', 0, '', 1, 1, 't'), ('late', 'free', 'k', '{}', 'pending', 0, '', '', 0, '', 1, 1, 't')",
    )
    .execute(pool)
    .await
    .unwrap();
    // SQLite has one writer; elsewhere the claim waits for the exhausted row.
    let mut holder = pool.acquire().await.unwrap();
    let statements: &[&'static str] = match Orm::driver().unwrap() {
        "sqlite" => &["BEGIN IMMEDIATE"],
        _ => &[
            "BEGIN",
            "SELECT id FROM rullst_outbox WHERE stream = 'late' AND event_key = 'exhausted' FOR UPDATE",
        ],
    };
    for &statement in statements {
        sqlx::raw_sql(statement)
            .execute(&mut *holder)
            .await
            .unwrap();
    }
    let waiting = tokio::spawn(async {
        let event = Outbox::claim_next("late", "worker", 2, 5)
            .await
            .expect("claim")
            .expect("the free row");
        (event.claim_expires_at_epoch - unix_now(), event)
    });
    tokio::time::sleep(std::time::Duration::from_millis(3_300)).await;
    assert!(!waiting.is_finished(), "the claim waits for the lock");
    sqlx::raw_sql("COMMIT").execute(&mut *holder).await.unwrap();
    drop(holder);
    let (left, event) = waiting.await.unwrap();
    assert_eq!(key_of(&event), "free");
    // The clock may pass a full second between the claim and this check.
    assert!(
        (1..=2).contains(&left),
        "{left} s of the 2 s lease are left"
    );
    assert!(
        Outbox::acknowledge(event.id, &event.claim_key)
            .await
            .unwrap()
    );
    sqlx::query("DELETE FROM rullst_outbox")
        .execute(pool)
        .await
        .unwrap();
}

/// `fail` checks its policy before it touches the database.
async fn failure_policies_out_of_bounds_are_refused() {
    let long = "e".repeat(513);
    for (error, max_attempts, retry_delay_seconds) in [
        ("x", 0, 0),
        ("x", 101, 0),
        ("x", 5, -1),
        ("x", 5, 86_401),
        ("", 5, 0),
        (long.as_str(), 5, 0),
        ("line\nbreak", 5, 0),
    ] {
        let refused = Outbox::fail(1, "token", error, max_attempts, retry_delay_seconds)
            .await
            .expect_err("an out-of-bound failure policy");
        assert!(matches!(refused, Error::Validation(_)), "{refused}");
    }
    let longest = "e".repeat(512);
    for (error, max_attempts, retry_delay_seconds) in
        [("x", 1, 0), ("x", 100, 86_400), (longest.as_str(), 5, 0)]
    {
        // In bounds: no such claim, so nothing changes.
        assert!(
            !Outbox::fail(1, "token", error, max_attempts, retry_delay_seconds)
                .await
                .unwrap()
        );
    }
}

async fn claim(stream: &str, now: i64) -> Option<ClaimedOutboxEvent> {
    Outbox::claim_next_at(stream, "worker", now, 30, 5)
        .await
        .expect("claim")
}

fn key_of(event: &ClaimedOutboxEvent) -> String {
    event.event_key.clone()
}

async fn enqueue(stream: &'static str, event_key: &'static str) {
    Orm::transaction(move |_| {
        Box::pin(async move {
            Outbox::enqueue(
                stream,
                event_key,
                "test.created",
                &json!({"key": event_key}),
            )
            .await?;
            Ok::<(), Error>(())
        })
    })
    .await
    .expect("enqueue fixture event");
}

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("test clock must follow Unix epoch")
        .as_secs() as i64
}
