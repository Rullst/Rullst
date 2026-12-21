//! A direct `save()` whose write is rejected only when it commits, here by a
//! deferred foreign key: PostgreSQL and SQLite return the inserted `id`
//! first and check the key afterwards. The save returns the violation,
//! stores nothing and leaves the handle as it was, in its own transaction
//! (under a query timeout) and without one (since 13.1). MySQL and MariaDB
//! check every foreign key at once, which `constraint_violations` covers.

use super::save_recorder::Recorder;
use rullst_orm::{Error, Orm};

#[derive(Debug, Clone, Orm)]
#[orm(table = "contract_commit_lines", full_row_save)]
struct ContractCommitLine {
    id: i32,
    order_id: i32,
}

async fn execute(sql: &str) {
    Orm::raw(sql)
        .execute()
        .await
        .unwrap_or_else(|error| panic!("{sql}: {error}"));
}

async fn stored_orders() -> Vec<i32> {
    ContractCommitLine::query()
        .order_by("id")
        .get()
        .await
        .expect("read contract lines")
        .into_iter()
        .map(|line| line.order_id)
        .collect()
}

pub(super) async fn exercise() {
    let driver = Orm::driver().expect("initialized driver");
    if driver == "mysql" {
        return;
    }
    let id = if driver == "postgres" {
        "SERIAL PRIMARY KEY"
    } else {
        "INTEGER PRIMARY KEY AUTOINCREMENT"
    };
    execute("CREATE TABLE contract_commit_orders (id INTEGER PRIMARY KEY)").await;
    execute(&format!(
        "CREATE TABLE contract_commit_lines (id {id}, order_id INTEGER NOT NULL \
         REFERENCES contract_commit_orders(id) DEFERRABLE INITIALLY DEFERRED)"
    ))
    .await;
    let (recorder, _guard) = Recorder::install_local(&["contract_commit_"]);
    let timeout = rullst_orm::schema::get_query_timeout().map_or(0, |timeout| timeout.as_secs());

    // Seconds of query timeout, whether the application opted in to the
    // single-statement save, and the transactions the save then opens.
    for (seconds, opted_in, begins) in [(30, true, 1), (0, false, 1), (0, true, 0)] {
        Orm::set_query_timeout(seconds);
        Orm::set_single_statement_save(opted_in);
        let mut line = ContractCommitLine {
            id: 0,
            order_id: 404,
        };
        recorder.take();
        let saved = line.save().await;
        let seen = recorder.take();
        let stored = stored_orders().await;
        assert!(
            matches!(saved, Err(Error::ForeignKeyViolation { .. })),
            "{driver} timeout {seconds} opt-in {opted_in}: save() must report the failed commit: {saved:?} with \
             id {}, orders stored {stored:?}",
            line.id
        );
        assert_eq!(
            seen.begins, begins,
            "{driver} timeout {seconds} opt-in {opted_in}: transactions"
        );
        assert_eq!(
            stored, [0i32; 0],
            "{driver} timeout {seconds} opt-in {opted_in}: no row"
        );
        assert_eq!(
            line.id, 0,
            "{driver} timeout {seconds} opt-in {opted_in}: the handle is new"
        );

        execute("INSERT INTO contract_commit_orders (id) VALUES (404)").await;
        line.save().await.expect("retry with the order stored");
        assert_ne!(line.id, 0, "{driver} timeout {seconds} opt-in {opted_in}");
        assert_eq!(
            stored_orders().await,
            [404],
            "{driver} timeout {seconds} opt-in {opted_in}"
        );

        // An update is read to its end on every backend.
        line.order_id = 405;
        recorder.take();
        let saved = line.save().await;
        assert!(
            matches!(saved, Err(Error::ForeignKeyViolation { .. })),
            "{driver} timeout {seconds} opt-in {opted_in}: update to a missing order: {saved:?}"
        );
        assert_eq!(
            recorder.take().begins,
            begins,
            "{driver} timeout {seconds} opt-in {opted_in}"
        );
        assert_eq!(
            stored_orders().await,
            [404],
            "{driver} timeout {seconds} opt-in {opted_in}"
        );

        execute("DELETE FROM contract_commit_lines").await;
        execute("DELETE FROM contract_commit_orders").await;
    }

    Orm::set_single_statement_save(false);
    Orm::set_query_timeout(timeout);
    execute("DROP TABLE contract_commit_lines").await;
    execute("DROP TABLE contract_commit_orders").await;
}
