//! The outbox claim contract on PostgreSQL, in a disposable container.
//!
//! It runs wherever `strict-postgres` is enabled, the all-feature build
//! included, and skips without Docker unless `RULLST_REQUIRE_TESTCONTAINERS`
//! is set.
#![cfg(feature = "strict-postgres")]
#![allow(clippy::expect_used, clippy::unwrap_used)]

#[path = "outbox_claims/scenario.rs"]
mod scenario;

#[path = "driver_contract/save_recorder.rs"]
mod save_recorder;

use rullst_orm::{Error, Orm, Outbox};
use serde_json::json;
use std::time::Duration;
use testcontainers::runners::AsyncRunner;
use testcontainers_modules::postgres::Postgres;

#[tokio::test]
async fn claims_keep_their_order_and_skip_locked_rows_on_postgres() {
    let container = match Postgres::default().start().await {
        Ok(container) => container,
        Err(error) => {
            let required = std::env::var("RULLST_REQUIRE_TESTCONTAINERS")
                .is_ok_and(|value| matches!(value.trim(), "1" | "true" | "yes"));
            assert!(!required, "PostgreSQL testcontainer failed: {error}");
            eprintln!("Skipping the PostgreSQL outbox claim test without Docker: {error}");
            return;
        }
    };
    let host = container.get_host().await.unwrap();
    let port = container.get_host_port_ipv4(5432).await.unwrap();
    Orm::init(&format!(
        "postgres://postgres:postgres@{host}:{port}/postgres"
    ))
    .await
    .expect("initialize the PostgreSQL ORM");

    scenario::claim_contract(
        "SELECT COUNT(*) FROM pg_indexes WHERE tablename = 'rullst_outbox' AND indexname IN ('rullst_outbox_claim_idx', 'rullst_outbox_attempts_idx')",
    )
    .await;

    // A row another transaction holds is skipped, not waited for.
    for key in ["locked-1", "locked-2"] {
        Orm::transaction(move |_| {
            Box::pin(async move {
                Outbox::enqueue("locked-stream", key, "test.created", &json!({})).await?;
                Ok::<(), Error>(())
            })
        })
        .await
        .unwrap();
    }
    let mut holder = Orm::pool().unwrap().begin().await.unwrap();
    let (locked,): (i64,) = sqlx::query_as(
        "SELECT id FROM rullst_outbox WHERE stream = 'locked-stream' ORDER BY id LIMIT 1 FOR UPDATE",
    )
    .fetch_one(&mut *holder)
    .await
    .unwrap();
    let claimed = tokio::time::timeout(
        Duration::from_secs(10),
        Outbox::claim_next("locked-stream", "worker", 30, 5),
    )
    .await
    .expect("a claim does not wait for a locked row")
    .unwrap()
    .expect("the unlocked row is claimed");
    assert_ne!(claimed.id, locked);
    assert_eq!(claimed.event_key, "locked-2");
    holder.rollback().await.unwrap();

    a_new_event_takes_one_statement().await;
    a_view_over_the_table_takes_events().await;
    triggers_on_the_table_keep_their_say().await;
}

async fn enqueue(stream: &'static str) -> Result<rullst_orm::EnqueuedOutboxEvent, Error> {
    let mut transaction = Orm::begin_transaction().await?;
    let result = Outbox::enqueue_with_tx(
        &mut transaction,
        stream,
        "event",
        "test.created",
        &json!({"n": 1}),
    )
    .await;
    transaction.commit().await?;
    result
}

async fn a_new_event_takes_one_statement() {
    let (recorder, _guard) = save_recorder::Recorder::install_local(&["rullst_outbox"]);
    for (inserted, statements) in [(true, 1), (false, 2)] {
        recorder.take();
        let event = enqueue("counted").await.unwrap();
        assert_eq!(event.inserted, inserted);
        let seen = recorder.take().statements;
        assert_eq!(seen.len(), statements, "{seen:?}");
    }
}

/// A view has no `tableoid` and its table's triggers are not its own, so its
/// rows are always read back.
async fn a_view_over_the_table_takes_events() {
    execute("ALTER TABLE rullst_outbox RENAME TO stored_outbox").await;
    execute("CREATE VIEW rullst_outbox AS SELECT * FROM stored_outbox").await;
    let event = enqueue("viewed").await.unwrap();
    assert!(event.inserted);
    let replayed = enqueue("viewed").await.unwrap();
    assert_eq!((replayed.id, replayed.inserted), (event.id, false));
    let stored: Vec<(i64, String, String)> = sqlx::query_as(
        "SELECT id, event_kind, payload_json FROM stored_outbox WHERE stream = 'viewed'",
    )
    .fetch_all(Orm::pool().unwrap())
    .await
    .unwrap();
    let sent = (
        event.id,
        "test.created".to_string(),
        r#"{"n":1}"#.to_string(),
    );
    assert_eq!(stored, [sent]);
    execute("DROP VIEW rullst_outbox").await;
    execute("ALTER TABLE stored_outbox RENAME TO rullst_outbox").await;
}

/// The row is read back when the table has a trigger, before or after the
/// insert, so enqueue never accepts an event that is not stored as sent.
async fn triggers_on_the_table_keep_their_say() {
    for (when, body, expected) in [
        (
            "BEFORE",
            "NEW.stream := 'elsewhere'; RETURN NEW;",
            "missing",
        ),
        (
            "BEFORE",
            "NEW.event_key := 'elsewhere'; RETURN NEW;",
            "missing",
        ),
        (
            "BEFORE",
            "NEW.payload_json := '{}'; RETURN NEW;",
            "different",
        ),
        (
            "BEFORE",
            "NEW.insert_token := 'x'; RETURN NEW;",
            "not inserted",
        ),
        ("BEFORE", "RETURN NULL;", "missing"),
        ("BEFORE", "RETURN NEW;", "inserted"),
        ("AFTER", CHANGE, "different"),
        ("AFTER", DELETE, "missing"),
    ] {
        with_trigger(when, "ROW", body, expected).await;
    }
    with_trigger("AFTER", "STATEMENT", CHANGE, "different").await;
    with_trigger("AFTER", "STATEMENT", DELETE, "missing").await;

    // Triggers of a partitioned table: PostgreSQL gives the partition an
    // internal copy of a row trigger and none of a statement trigger.
    for statement in [
        "ALTER TABLE rullst_outbox RENAME TO plain_outbox",
        "CREATE TABLE rullst_outbox (LIKE plain_outbox INCLUDING DEFAULTS, UNIQUE (stream, event_key)) PARTITION BY LIST (stream)",
        "CREATE TABLE outbox_partition PARTITION OF rullst_outbox FOR VALUES IN ('triggered')",
    ] {
        execute(statement).await;
    }
    assert!(enqueue("triggered").await.unwrap().inserted);
    execute("DELETE FROM rullst_outbox").await;
    for level in ["ROW", "STATEMENT"] {
        with_trigger("AFTER", level, CHANGE, "different").await;
        with_trigger("AFTER", level, DELETE, "missing").await;
    }
}

const CHANGE: &str = "UPDATE rullst_outbox SET payload_json = '{}'; RETURN NULL;";
const DELETE: &str = "DELETE FROM rullst_outbox; RETURN NULL;";

async fn with_trigger(when: &str, level: &str, body: &str, expected: &str) {
    execute(&format!(
        "CREATE FUNCTION change_outbox() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN {body} END $$"
    ))
    .await;
    execute(&format!(
        "CREATE TRIGGER change_outbox {when} INSERT ON rullst_outbox FOR EACH {level} EXECUTE PROCEDURE change_outbox()"
    ))
    .await;
    let result = enqueue("triggered").await;
    let seen = match &result {
        Ok(event) if event.inserted => "inserted",
        Ok(_) => "not inserted",
        Err(Error::Validation(_)) => "different",
        Err(Error::DatabaseError(_)) => "missing",
        Err(error) => panic!("{when} {level} {body}: {error}"),
    };
    assert_eq!(seen, expected, "{when} {level} {body}: {result:?}");
    execute("DROP TRIGGER change_outbox ON rullst_outbox").await;
    execute("DROP FUNCTION change_outbox()").await;
    execute("DELETE FROM rullst_outbox").await;
}

async fn execute(statement: &str) {
    sqlx::query(sqlx::AssertSqlSafe(statement.to_string()))
        .execute(Orm::pool().unwrap())
        .await
        .unwrap();
}
