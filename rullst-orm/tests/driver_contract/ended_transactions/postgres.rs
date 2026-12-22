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

pub(super) async fn version() -> i32 {
    let (version,): (i32,) =
        sqlx::query_as("SELECT CAST(current_setting('server_version_num') AS INTEGER)")
            .fetch_one(Orm::pool().expect("pool"))
            .await
            .expect("PostgreSQL version");
    version
}
