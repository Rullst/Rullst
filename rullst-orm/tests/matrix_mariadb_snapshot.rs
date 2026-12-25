//! MariaDB 11.6.2 and later end a transaction that writes a row changed since
//! its snapshot (error 1020, `innodb_snapshot_isolation`), which the version
//! of `matrix_mariadb` does not do.
#![cfg(not(any(feature = "strict-sqlite", feature = "strict-postgres")))]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

#[path = "driver_contract/column_modifiers.rs"]
mod column_modifiers;

use rullst_orm::{Error, Orm};
use testcontainers::{ImageExt, runners::AsyncRunner};
use testcontainers_modules::mariadb::Mariadb;

#[tokio::test]
async fn a_snapshot_conflict_ends_the_managed_transaction() {
    let container = match Mariadb::default().with_tag("11.8").start().await {
        Ok(container) => container,
        Err(error) => {
            support::handle_container_start_error("MariaDB", error);
            return;
        }
    };
    let host = container.get_host().await.expect("MariaDB host");
    let port = container
        .get_host_port_ipv4(3306)
        .await
        .expect("MariaDB port");
    Orm::init(&format!("mysql://root@{host}:{port}/test"))
        .await
        .expect("initialize MariaDB");
    column_modifiers::exercise().await;
    let pool = Orm::pool().expect("pool");
    for sql in [
        "CREATE TABLE snapshot_rows (id INT PRIMARY KEY, n INT NOT NULL)",
        "INSERT INTO snapshot_rows (id, n) VALUES (1, 0)",
    ] {
        sqlx::query(sql).execute(pool).await.expect(sql);
    }

    let result = Orm::transaction(|_| {
        Box::pin(async {
            Orm::raw("INSERT INTO snapshot_rows (id, n) VALUES (2, 0)")
                .execute()
                .await?;
            Orm::raw("SELECT id, n FROM snapshot_rows WHERE id = 1")
                .map_to::<(i32, i32)>()
                .await?;
            // Another transaction changes the row after this one's snapshot.
            sqlx::query("UPDATE snapshot_rows SET n = 1 WHERE id = 1")
                .execute(Orm::pool()?)
                .await?;
            let conflict = Orm::raw("UPDATE snapshot_rows SET n = 2 WHERE id = 1")
                .execute()
                .await;
            assert!(
                matches!(&conflict, Err(Error::DatabaseError(message)) if message.contains("1020")),
                "{conflict:?}"
            );
            let later = Orm::raw("INSERT INTO snapshot_rows (id, n) VALUES (3, 0)")
                .execute()
                .await;
            assert!(later.is_err(), "a later statement ran on its own");
            Ok::<_, Error>(())
        })
    })
    .await;
    assert!(
        matches!(&result, Err(Error::DatabaseError(message)) if message.contains("ended this whole transaction")),
        "{result:?}"
    );
    let rows: Vec<(i32, i32)> = sqlx::query_as("SELECT id, n FROM snapshot_rows ORDER BY id")
        .fetch_all(pool)
        .await
        .expect("read rows");
    assert_eq!(rows, [(1, 1)]);
}
