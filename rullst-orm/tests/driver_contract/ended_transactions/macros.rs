//! Statements the application sends through `execute_query!` and
//! `dispatch_executor!`, whose text the ORM cannot read.

use rullst_orm::{Error, Orm};

use super::{Warnings, insert, note, run, take_notes};

async fn send(sql: &'static str, dispatch: bool) -> Result<(), Error> {
    if dispatch {
        rullst_orm::dispatch_executor!(pool, |executor| sqlx::query(sql).execute(executor).await)?;
    } else {
        rullst_orm::execute_query!(sqlx::query(sql), execute, pool)?;
    }
    Ok(())
}

/// A strict transaction asks the database before its commit; without the
/// switch nothing is asked or logged and 13.0's result stays, where only
/// SQLite's own commit fails.
pub(super) async fn control_is_reported_at_the_commit(driver: &'static str, strict: bool) {
    let (warnings, _guard) = Warnings::watch();
    for (sql, stored) in [
        ("ROLLBACK", &["after"][..]),
        ("COMMIT", &["after", "before"]),
    ] {
        for dispatch in [false, true] {
            let result = Orm::transaction(move |_| {
                Box::pin(async move {
                    run(&insert("before")).await;
                    send(sql, dispatch).await?;
                    run(&insert("after")).await;
                    Ok::<_, Error>(())
                })
            })
            .await;
            let case = format!("{driver} {sql} dispatch {dispatch} strict {strict}: {result:?}");
            if strict {
                assert_reported(&result, &case);
            } else if driver == "sqlite" {
                assert!(
                    matches!(&result, Err(Error::DatabaseError(message)) if message.contains("cannot commit")),
                    "{case}"
                );
            } else {
                assert!(result.is_ok(), "{case}");
            }
            assert_eq!(warnings.take(), 0, "{case}");
            assert_eq!(take_notes().await, stored, "{case}");
        }
    }
}

/// After a failed statement PostgreSQL's cheaper probe also succeeds outside
/// a transaction.
pub(super) async fn control_after_a_failed_statement_is_reported() {
    run(&insert("taken")).await;
    let result = Orm::transaction(|_| {
        Box::pin(async {
            assert!(Orm::raw(insert("taken")).execute().await.is_err());
            send("ROLLBACK", false).await?;
            run(&insert("after")).await;
            Ok::<_, Error>(())
        })
    })
    .await;
    assert_reported(&result, "a failed statement, then ROLLBACK");
    assert_eq!(take_notes().await, ["after", "taken"]);
}

/// Statements that do not end the transaction change nothing, nested ones
/// and saves around them included.
pub(super) async fn other_statements_commit() {
    for dispatch in [false, true] {
        Orm::transaction(move |_| {
            Box::pin(async move {
                send(
                    "INSERT INTO contract_ended_notes (body) VALUES ('before')",
                    dispatch,
                )
                .await?;
                Orm::transaction(move |_| {
                    Box::pin(async move { send("SELECT 1", dispatch).await })
                })
                .await?;
                note("saved").save().await
            })
        })
        .await
        .expect("an ordinary transaction commits");
        assert_eq!(take_notes().await, ["before", "saved"]);
    }
}

fn assert_reported(result: &Result<(), Error>, case: &str) {
    assert!(
        matches!(result, Err(Error::DatabaseError(message))
            if message.starts_with("a statement sent through execute_query!")),
        "{case}: {result:?}"
    );
}
