//! The cases that only PostgreSQL has.

use rullst_orm::{Error, Orm};

use super::{assert_ended, insert, run, take_notes};

/// A savepoint of the application's own on the shared handle: SQLx has
/// rolled the transaction back, so the call fails with or without the switch.
pub(super) async fn failed_savepoint_on_the_handle() {
    for later_call in [false, true] {
        run(&insert("taken")).await;
        let result = Orm::transaction(move |handle| {
            Box::pin(async move {
                run(&insert("before")).await;
                {
                    let mut held = handle.lock().await;
                    let transaction = held.as_mut().ok_or(Error::RecordNotFound)?;
                    let failed = sqlx::raw_sql("SELECT nope").execute(&mut **transaction);
                    assert!(failed.await.is_err());
                    assert!(sqlx::Connection::begin(&mut **transaction).await.is_err());
                }
                if later_call {
                    assert_ended(Orm::raw(insert("after")).execute().await, "after");
                }
                Ok::<_, Error>(())
            })
        })
        .await;
        assert_ended(result, "a transaction rolled back by SQLx");
        assert_eq!(take_notes().await, ["taken"]);
    }
}

/// Going back to a savepoint of the application's own repairs the transaction,
/// through every plain way to send a statement.
pub(super) async fn savepoint_repairs_a_failed_transaction() {
    for through_macro in [false, true] {
        run(&insert("taken")).await;
        Orm::transaction(move |_| {
            Box::pin(async move {
                run(&insert("before")).await;
                run("SAVEPOINT mine").await;
                assert!(Orm::raw(insert("taken")).execute().await.is_err());
                assert!(Orm::raw(insert("refused")).execute().await.is_err());
                if through_macro {
                    let back = sqlx::query("ROLLBACK TO SAVEPOINT mine");
                    rullst_orm::execute_query!(back, execute, pool)?;
                } else {
                    run("ROLLBACK TO SAVEPOINT mine").await;
                }
                run(&insert("after")).await;
                super::note("saved").save().await
            })
        })
        .await
        .expect("a repaired transaction commits");
        assert_eq!(take_notes().await, ["after", "before", "saved", "taken"]);
    }
}

/// Without strict transactions, ending a failed transaction with raw SQL and
/// going on keeps 13.0's result. PostgreSQL answers each of these with a
/// rollback.
pub(super) async fn own_control_repairs_a_failed_transaction() {
    let mut statements = vec![
        "ROLLBACK",
        "ABORT",
        "COMMIT",
        "END",
        "PREPARE TRANSACTION 'contract'",
    ];
    if version().await >= 120_000 {
        statements.extend(["ROLLBACK AND CHAIN", "COMMIT AND CHAIN"]);
    }
    for sql in statements {
        run(&insert("taken")).await;
        Orm::transaction(move |_| {
            Box::pin(async move {
                run(&insert("before")).await;
                assert!(Orm::raw(insert("taken")).execute().await.is_err());
                run(sql).await;
                run(&insert("retry")).await;
                Ok::<_, Error>(())
            })
        })
        .await
        .unwrap_or_else(|error| panic!("{sql}: {error}"));
        assert_eq!(take_notes().await, ["retry", "taken"], "{sql}");
    }
}

pub(super) async fn version() -> i32 {
    let (version,): (i32,) =
        sqlx::query_as("SELECT CAST(current_setting('server_version_num') AS INTEGER)")
            .fetch_one(Orm::pool().expect("pool"))
            .await
            .expect("PostgreSQL version");
    version
}
