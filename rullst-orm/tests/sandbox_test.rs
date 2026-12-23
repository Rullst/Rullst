#![cfg(not(any(feature = "strict-postgres", feature = "strict-mysql")))]

use rullst_orm::schema::{Blueprint, Schema};
use std::fs;
use std::sync::Once;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(rullst_orm::Orm, Debug, Clone, PartialEq)]
#[orm(table = "sandbox_users", full_row_save)]
pub struct SandboxUser {
    pub id: i32,
    pub name: String,
}

static INIT: Once = Once::new();
const DB_FILE: &str = "sandbox_test.db";

fn init_db() {
    INIT.call_once(|| {
        let _ = fs::remove_file(DB_FILE);
        unsafe {
            std::env::set_var("DATABASE_URL", format!("sqlite:{}?mode=rwc", DB_FILE));
        }
    });
}

#[rullst_orm::test]
async fn test_sandbox_isolation_part_1() {
    init_db();

    // We expect the schema to be created, but since they run in parallel, one might create it first
    let _ = Schema::create("sandbox_users", |t: &mut Blueprint| {
        t.id();
        t.string("name").not_null();
    })
    .await;

    let mut user = SandboxUser {
        id: 0,
        name: "Alice".to_string(),
    };
    user.save().await.unwrap();

    let users = SandboxUser::query().get().await.unwrap();
    // In this transaction, Alice should be there
    assert!(users.iter().any(|u| u.name == "Alice"));
}

#[rullst_orm::test]
async fn test_sandbox_isolation_part_2() {
    init_db();

    // We expect the schema to be created, but since they run in parallel, one might create it first
    let _ = Schema::create("sandbox_users", |t: &mut Blueprint| {
        t.id();
        t.string("name").not_null();
    })
    .await;

    // Wait slightly to ensure part 1 might have inserted Alice if they run parallel
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;

    let _users = SandboxUser::query().get().await.unwrap();

    let mut user = SandboxUser {
        id: 0,
        name: "Bob".to_string(),
    };
    user.save().await.unwrap();

    let users = SandboxUser::query().get().await.unwrap();
    assert!(users.iter().any(|u| u.name == "Bob"));
}

/// A sandboxed test may return `Result` and use `?`. Run only through
/// `sandboxed_errors_reach_the_test_harness`, which expects its error.
#[rullst_orm::test]
#[ignore = "invoked by sandboxed_errors_reach_the_test_harness"]
async fn failing_sandboxed_test() -> Result<(), rullst_orm::Error> {
    init_db();
    let _ = Schema::create("sandbox_users", |t: &mut Blueprint| {
        t.id();
        t.string("name").not_null();
    })
    .await;
    let mut user = SandboxUser {
        id: 0,
        name: "Carol".to_string(),
    };
    user.save().await?;
    Err(rullst_orm::Error::Validation(
        "the sandboxed assertion failed".to_string(),
    ))
}

#[test]
fn sandboxed_errors_reach_the_test_harness() {
    assert!(matches!(
        failing_sandboxed_test(),
        Err(rullst_orm::Error::Validation(message)) if message == "the sandboxed assertion failed"
    ));
}

#[derive(rullst_orm::Orm, Debug, Clone, PartialEq)]
#[orm(table = "sandbox_events", full_row_save)]
pub struct SandboxEvent {
    pub id: i32,
    pub name: String,
}

static COMMITTED_EVENTS: AtomicUsize = AtomicUsize::new(0);

/// A `committed` callback that queries the ORM, as an audit forwarder might.
struct CommittedQuery;

#[rullst_orm::async_trait]
impl SandboxEventObserver for CommittedQuery {
    async fn committed(
        &self,
        _event: &rullst_orm::ModelCommittedEvent,
    ) -> Result<(), rullst_orm::Error> {
        SandboxEvent::query().count().await?;
        COMMITTED_EVENTS.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

/// Sandboxed writes are rolled back, so their post-commit effects never run,
/// and a `committed` callback cannot run while `save()` holds the sandbox.
#[rullst_orm::test]
async fn sandboxed_writes_discard_their_post_commit_effects() {
    init_db();
    let _ = Schema::create("sandbox_events", |t: &mut Blueprint| {
        t.id();
        t.string("name").not_null();
    })
    .await;
    SandboxEvent::observe(std::sync::Arc::new(CommittedQuery));
    let mut event = SandboxEvent {
        id: 0,
        name: "rolled back".to_string(),
    };
    tokio::time::timeout(std::time::Duration::from_secs(5), event.save())
        .await
        .expect("save must not wait for its own sandbox transaction")
        .expect("sandboxed save");
    assert!(event.id > 0);
    assert_eq!(COMMITTED_EVENTS.load(Ordering::SeqCst), 0);
}

/// A statement that ends the sandbox transaction leaves no later row behind.
#[rullst_orm::test]
async fn an_ended_sandbox_transaction_refuses_later_statements() {
    init_db();
    for sql in [
        "CREATE TABLE sandbox_unique (name TEXT UNIQUE)",
        "INSERT INTO sandbox_unique (name) VALUES ('taken')",
    ] {
        rullst_orm::Orm::raw(sql).execute().await.unwrap();
    }
    let duplicate =
        rullst_orm::Orm::raw("INSERT OR ROLLBACK INTO sandbox_unique (name) VALUES ('taken')")
            .execute()
            .await;
    assert!(duplicate.is_err());
    let later = rullst_orm::Orm::raw("CREATE TABLE sandbox_leaked (n INT)")
        .execute()
        .await;
    assert!(
        matches!(&later, Err(rullst_orm::Error::DatabaseError(message)) if message.contains("ended this whole transaction")),
        "{later:?}"
    );
}
