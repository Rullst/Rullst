//! `within_transaction()` migrations on MySQL and MariaDB, whose DDL commits
//! the runner's transaction.

use std::sync::Mutex;

use rullst_orm::db::Transaction;
use rullst_orm::schema::{Migration, Schema, run_artisan_with_args};
use rullst_orm::{Error, Orm};

use super::{insert, mysql, run, take_notes};

const NAME: &str = "m20261222_000001_ignored_error";
const TABLE: &str = "contract_ended_migrated";

/// Ignores an `HY000` error after DDL, or a deadlock with the transaction it
/// holds, which a migration cannot open itself.
struct Ignoring(Mutex<Option<Transaction<'static>>>);

#[rullst_orm::async_trait]
impl Migration for Ignoring {
    fn name(&self) -> &'static str {
        NAME
    }

    fn within_transaction(&self) -> bool {
        true
    }

    async fn up(&self) -> Result<(), Error> {
        let other = self.0.lock().expect("lock").take();
        match other {
            None => {
                Schema::create(TABLE, |table| {
                    table.id();
                })
                .await?;
                // `n` has no default.
                let failed = Orm::raw("INSERT INTO contract_ended_rows () VALUES ()")
                    .execute()
                    .await;
                assert!(failed.is_err(), "{failed:?}");
                run(&insert("after")).await;
            }
            Some(other) => {
                run(&insert("before")).await;
                mysql::lose_a_deadlock(other).await;
            }
        }
        Ok(())
    }

    async fn down(&self) -> Result<(), Error> {
        Schema::drop_if_exists(TABLE).await
    }
}

async fn artisan(command: &str, other: Option<Transaction<'static>>) -> Result<(), Error> {
    let migration = Ignoring(Mutex::new(other));
    let arguments = ["artisan".to_string(), command.to_string()];
    run_artisan_with_args(&arguments, vec![Box::new(migration)], Vec::new()).await
}

async fn recorded() -> i64 {
    let (count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM migrations WHERE migration = ?")
        .bind(NAME)
        .fetch_one(Orm::pool().expect("pool"))
        .await
        .expect("count records");
    count
}

/// An ignored error is no sign of a lost transaction there, except a deadlock.
pub(super) async fn ignored_errors() {
    artisan("migrate", None)
        .await
        .expect("an ignored error after DDL keeps 13.0's result");
    assert_eq!(recorded().await, 1);
    assert_eq!(take_notes().await, ["after"]);
    artisan("migrate:rollback", None).await.expect("roll back");
    assert_eq!(recorded().await, 0);

    let other = mysql::lock_other_rows().await;
    let lost = artisan("migrate", Some(other)).await;
    assert!(
        matches!(&lost, Err(Error::DatabaseError(message)) if message.contains("the database ended this whole transaction")),
        "{lost:?}"
    );
    assert_eq!(recorded().await, 0, "a lost migration is not recorded");
    assert_eq!(take_notes().await, Vec::<String>::new());
}
