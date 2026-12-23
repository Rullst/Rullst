//! The cases that only MySQL and MariaDB have.

use std::time::Duration;

use rullst_orm::{Error, Orm};

use super::{assert_ended, insert, note, run, take_notes};

/// Another transaction that holds every row but the first.
pub(super) async fn lock_other_rows() -> rullst_orm::db::Transaction<'static> {
    let mut other = Orm::begin_transaction().await.expect("other transaction");
    sqlx::query("UPDATE contract_ended_rows SET n = n + 1 WHERE id >= 2")
        .execute(&mut *other)
        .await
        .expect("lock rows");
    other
}

/// Takes the first row, for which `other` then waits, and asks for the
/// second. InnoDB rolls back the transaction that changed fewer rows, which
/// is the caller's.
pub(super) async fn lose_a_deadlock(mut other: rullst_orm::db::Transaction<'static>) {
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
}

pub(super) async fn deadlock_victim() {
    for closure_fails in [false, true] {
        let other = lock_other_rows().await;
        let result = Orm::transaction(move |_| {
            Box::pin(async move {
                run(&insert("before")).await;
                lose_a_deadlock(other).await;
                assert_ended(
                    Orm::raw(insert("after")).execute().await,
                    "raw after deadlock",
                );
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

/// DDL commits the transaction. After a later error the ORM asks the server,
/// which has no transaction, so nothing more is stored.
pub(super) async fn error_after_an_implicit_commit() {
    let result = Orm::transaction(|_| {
        Box::pin(async {
            run(&insert("before")).await;
            run("CREATE TABLE contract_ended_ddl (id INT)").await;
            // HY000: `n` has no default.
            let failed = Orm::raw("INSERT INTO contract_ended_rows () VALUES ()")
                .execute()
                .await;
            assert!(failed.is_err(), "{failed:?}");
            assert_ended(Orm::raw(insert("after")).execute().await, "after DDL");
            Ok::<_, Error>(())
        })
    })
    .await;
    run("DROP TABLE contract_ended_ddl").await;
    assert_ended(result, "a transaction that DDL committed");
    assert_eq!(take_notes().await, ["before"]);
}

/// Lock wait timeout (1205) undoes only its own statement by default, so the
/// transaction goes on.
pub(super) async fn lock_wait_timeout_keeps_the_transaction() {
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

/// A trigger may signal the deadlock's SQLSTATE 40001; InnoDB then undoes only
/// the statement.
pub(super) async fn signalled_deadlock_state_keeps_the_transaction() {
    let pool = Orm::pool().expect("pool");
    sqlx::raw_sql(
        "CREATE TRIGGER contract_ended_signal BEFORE UPDATE ON contract_ended_notes \
         FOR EACH ROW SIGNAL SQLSTATE '40001' SET MESSAGE_TEXT = 'refused'",
    )
    .execute(pool)
    .await
    .expect("create trigger");
    let result = Orm::transaction(|_| {
        Box::pin(async {
            run(&insert("before")).await;
            let signalled = Orm::raw("UPDATE contract_ended_notes SET body = 'changed'")
                .execute()
                .await;
            assert!(signalled.is_err(), "{signalled:?}");
            run(&insert("after")).await;
            Ok::<_, Error>(())
        })
    })
    .await;
    sqlx::raw_sql("DROP TRIGGER contract_ended_signal")
        .execute(pool)
        .await
        .expect("drop trigger");
    result.expect("commit after a signalled error");
    assert_eq!(take_notes().await, ["after", "before"]);
}

/// MariaDB's `BEGIN NOT ATOMIC` opens a block; MySQL has no such statement.
pub(super) async fn compound_statement_is_not_transaction_control() {
    Orm::transaction(|_| {
        Box::pin(async {
            run(&insert("before")).await;
            let compound = Orm::raw("BEGIN NOT ATOMIC SELECT 1; END").execute().await;
            if let Err(error) = compound {
                assert!(
                    matches!(&error, Error::DatabaseError(message) if message.contains("1064")),
                    "{error:?}"
                );
            }
            Ok::<_, Error>(())
        })
    })
    .await
    .expect("commit after a compound statement");
    assert_eq!(take_notes().await, ["before"]);
}
