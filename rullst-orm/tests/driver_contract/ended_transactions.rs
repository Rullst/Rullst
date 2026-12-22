//! A managed transaction that the database, or the application's own SQL,
//! ended before its closure returned: nothing after that point commits on its
//! own, and the call never reports a commit that did not happen.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use rullst_orm::post_commit::after_commit;
use rullst_orm::schema::{Blueprint, Schema};
use rullst_orm::{Error, Orm, RowSnapshot};

#[derive(Debug, Clone, Orm)]
#[orm(table = "contract_ended_notes")]
struct ContractEndedNote {
    id: i32,
    body: String,
    #[sqlx(skip)]
    snapshot: RowSnapshot,
}

fn note(body: &str) -> ContractEndedNote {
    ContractEndedNote {
        id: 0,
        body: body.to_string(),
        snapshot: RowSnapshot::default(),
    }
}

fn insert(body: &str) -> String {
    format!("INSERT INTO contract_ended_notes (body) VALUES ('{body}')")
}

async fn run(sql: &str) {
    Orm::raw(sql).execute().await.expect(sql);
}

/// The stored notes; empties the table for the next case.
async fn take_notes() -> Vec<String> {
    let mut bodies: Vec<String> = ContractEndedNote::query()
        .get()
        .await
        .expect("read notes")
        .into_iter()
        .map(|note| note.body)
        .collect();
    bodies.sort();
    run("DELETE FROM contract_ended_notes").await;
    bodies
}

fn assert_ended<T: std::fmt::Debug>(result: Result<T, Error>, case: &str) {
    assert!(
        matches!(&result, Err(Error::DatabaseError(message))
            if message.starts_with("the database rolled back this whole transaction")),
        "{case}: {result:?}"
    );
}

pub(super) async fn exercise() {
    Schema::create("contract_ended_notes", |table: &mut Blueprint| {
        table.id();
        table.string("body").not_null().unique().col_type = "VARCHAR(100)".to_string();
    })
    .await
    .expect("create notes");
    Schema::create("contract_ended_rows", |table: &mut Blueprint| {
        table.id();
        table.integer("n").not_null();
    })
    .await
    .expect("create rows");
    for _ in 0..20 {
        run("INSERT INTO contract_ended_rows (n) VALUES (0)").await;
    }

    let driver = Orm::driver().expect("driver");
    swallowed_error(driver).await;
    recovered_error_still_commits(driver).await;
    if driver == "mysql" {
        deadlock_victim().await;
        lock_wait_timeout_keeps_the_transaction().await;
    }
    own_transaction_control(driver).await;
    spawned_work_is_outside_the_transaction(driver).await;

    for table in ["contract_ended_notes", "contract_ended_rows"] {
        Schema::drop_if_exists(table).await.expect("drop table");
    }
}

/// PostgreSQL aborts the transaction on any error and SQLite ends it for
/// `OR ROLLBACK`; MySQL keeps it for a duplicate key.
async fn swallowed_error(driver: &'static str) {
    run(&insert("taken")).await;
    let callbacks = Arc::new(AtomicUsize::new(0));
    let ran = callbacks.clone();
    let result = Orm::transaction(move |_| {
        Box::pin(async move {
            after_commit(move || async move {
                ran.fetch_add(1, Ordering::SeqCst);
                Ok(())
            })
            .await?;
            run(&insert("before")).await;
            let failing = if driver == "sqlite" {
                insert("taken").replacen("INSERT", "INSERT OR ROLLBACK", 1)
            } else {
                insert("taken")
            };
            let failed = Orm::raw(failing).execute().await;
            assert!(
                matches!(failed, Err(Error::UniqueViolation { .. })),
                "{failed:?}"
            );
            let later = Orm::raw(insert("after")).execute().await;
            let saved = note("saved").save().await;
            // On PostgreSQL the failed save ends the transaction.
            let again = Orm::raw(insert("again")).execute().await;
            let read = ContractEndedNote::query().count().await;
            match driver {
                "mysql" => {
                    later.expect("a duplicate key keeps a MySQL transaction");
                    saved.expect("save");
                    again.expect("second raw statement");
                    read.expect("read");
                }
                "postgres" => {
                    assert!(later.is_err() && saved.is_err());
                    assert_ended(again, "raw statement after a failed save");
                    assert_ended(read, "read after a failed save");
                }
                _ => {
                    assert_ended(later, "raw statement");
                    assert_ended(saved, "model save");
                    assert_ended(again, "second raw statement");
                    assert_ended(read, "read");
                    let nested = Orm::transaction(|_| Box::pin(async { Ok::<_, Error>(()) })).await;
                    assert_ended(nested, "nested transaction");
                }
            }
            Ok::<_, Error>(())
        })
    })
    .await;
    if driver == "mysql" {
        result.expect("the transaction was still open");
        assert_eq!(callbacks.load(Ordering::SeqCst), 1);
        assert_eq!(
            take_notes().await,
            ["after", "again", "before", "saved", "taken"]
        );
    } else {
        assert_ended(result, "commit after a swallowed error");
        assert_eq!(callbacks.load(Ordering::SeqCst), 0);
        assert_eq!(take_notes().await, ["taken"]);
    }
}

/// An error whose savepoint was rolled back leaves the transaction usable.
async fn recovered_error_still_commits(driver: &str) {
    run(&insert("taken")).await;
    Orm::transaction(|_| {
        Box::pin(async move {
            run(&insert("before")).await;
            let nested = Orm::transaction(|_| Box::pin(async { note("taken").save().await })).await;
            assert!(
                matches!(nested, Err(Error::UniqueViolation { .. })),
                "{nested:?}"
            );
            assert!(note("taken").save().await.is_err());
            run(&insert("after")).await;
            Ok::<_, Error>(())
        })
    })
    .await
    .unwrap_or_else(|error| panic!("{driver}: {error}"));
    assert_eq!(take_notes().await, ["after", "before", "taken"]);
}

/// Locks every row but the first in another transaction, which then waits for
/// the first row while the managed transaction asks for the second. InnoDB
/// rolls back the transaction that changed fewer rows.
async fn deadlock_victim() {
    for closure_fails in [false, true] {
        let mut other = Orm::begin_transaction().await.expect("other transaction");
        sqlx::query("UPDATE contract_ended_rows SET n = n + 1 WHERE id >= 2")
            .execute(&mut *other)
            .await
            .expect("lock rows");
        let result = Orm::transaction(move |_| {
            Box::pin(async move {
                run(&insert("before")).await;
                run("UPDATE contract_ended_rows SET n = n + 1 WHERE id = 1").await;
                let blocked = tokio::spawn(async move {
                    sqlx::query("UPDATE contract_ended_rows SET n = n + 1 WHERE id = 1")
                        .execute(&mut *other)
                        .await
                        .expect("the survivor of the deadlock");
                    other.rollback().await.expect("rollback");
                });
                tokio::time::sleep(Duration::from_millis(500)).await;
                let victim = Orm::raw("UPDATE contract_ended_rows SET n = n + 1 WHERE id = 2")
                    .execute()
                    .await;
                assert!(
                    matches!(&victim, Err(Error::DatabaseError(message)) if message.contains("1213")),
                    "{victim:?}"
                );
                blocked.await.expect("survivor");
                assert_ended(Orm::raw(insert("after")).execute().await, "raw after deadlock");
                assert_ended(note("saved").save().await, "save after deadlock");
                if closure_fails {
                    return Err(Error::Internal("closure failed".to_string()));
                }
                Ok(())
            })
        })
        .await;
        if closure_fails {
            assert!(
                matches!(&result, Err(Error::Internal(message)) if message == "closure failed"),
                "{result:?}"
            );
        } else {
            assert_ended(result, "commit after a deadlock");
        }
        assert_eq!(take_notes().await, Vec::<String>::new());
    }
}

/// Lock wait timeout (1205) undoes only its own statement by default, so the
/// transaction goes on.
async fn lock_wait_timeout_keeps_the_transaction() {
    let mut other = Orm::begin_transaction().await.expect("other transaction");
    sqlx::query("UPDATE contract_ended_rows SET n = n + 1 WHERE id = 1")
        .execute(&mut *other)
        .await
        .expect("lock a row");
    Orm::transaction(|_| {
        Box::pin(async move {
            run("SET SESSION innodb_lock_wait_timeout = 1").await;
            run(&insert("before")).await;
            let waited = Orm::raw("UPDATE contract_ended_rows SET n = n + 1 WHERE id = 1")
                .execute()
                .await;
            assert!(
                matches!(&waited, Err(Error::DatabaseError(message)) if message.contains("1205")),
                "{waited:?}"
            );
            run(&insert("after")).await;
            run("SET SESSION innodb_lock_wait_timeout = 50").await;
            Ok::<_, Error>(())
        })
    })
    .await
    .expect("commit after a lock wait timeout");
    other.rollback().await.expect("rollback");
    assert_eq!(take_notes().await, ["after", "before"]);
}

async fn own_transaction_control(driver: &str) {
    let mut statements = vec!["ROLLBACK", "commit;", "/* done */ COMMIT"];
    if driver == "mysql" {
        statements.extend(["BEGIN", "START TRANSACTION"]);
    }
    for sql in statements {
        let refused = Orm::transaction(move |_| {
            Box::pin(async move {
                run(&insert("before")).await;
                Orm::raw(sql).execute().await?;
                run(&insert("after")).await;
                Ok::<_, Error>(())
            })
        })
        .await;
        assert!(
            matches!(&refused, Err(Error::Validation(message)) if message.contains("Orm::transaction")),
            "{driver} {sql}: {refused:?}"
        );
        assert_eq!(take_notes().await, Vec::<String>::new(), "{driver} {sql}");
    }
    // Savepoints of the application's own stay available, except that MySQL
    // (not MariaDB) cannot prepare the statement, which is its own answer.
    Orm::transaction(|_| {
        Box::pin(async move {
            if let Err(error) = Orm::raw("SAVEPOINT mine").execute().await {
                assert!(
                    matches!(&error, Error::DatabaseError(message) if message.contains("1295")),
                    "SAVEPOINT mine: {error:?}"
                );
                run(&insert("kept")).await;
                return Ok(());
            }
            run(&insert("undone")).await;
            run("ROLLBACK TO SAVEPOINT mine").await;
            run(&insert("kept")).await;
            Ok::<_, Error>(())
        })
    })
    .await
    .expect("application savepoint");
    assert_eq!(take_notes().await, ["kept"]);
}

/// `tokio::spawn` starts a task without the caller's transaction: its writes
/// commit on their own. `Orm::ensure_in_transaction` makes that an error.
async fn spawned_work_is_outside_the_transaction(driver: &'static str) {
    assert!(matches!(
        Orm::ensure_in_transaction(),
        Err(Error::Validation(_))
    ));
    let result = Orm::transaction(move |_| {
        Box::pin(async move {
            Orm::ensure_in_transaction()?;
            let guarded = tokio::spawn(async {
                Orm::ensure_in_transaction()?;
                Orm::raw(insert("guarded")).execute().await
            })
            .await
            .expect("guarded task");
            assert!(matches!(guarded, Err(Error::Validation(_))), "{guarded:?}");
            // SQLite allows one writer: spawn before this transaction writes.
            tokio::spawn(async { run(&insert("spawned")).await })
                .await
                .expect("spawned task");
            run(&insert("inside")).await;
            Err::<(), _>(Error::Internal("roll back".to_string()))
        })
    })
    .await;
    assert!(
        matches!(result, Err(Error::Internal(_))),
        "{driver}: {result:?}"
    );
    assert_eq!(take_notes().await, ["spawned"], "{driver}");
    assert!(Orm::ensure_in_transaction().is_err());
}
