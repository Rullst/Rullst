//! A direct `save()` that inserts without a transaction (since 13.1, with the
//! query timeout off) reports a commit that fails, on SQLite.
//!
//! Outside a transaction SQLite commits a statement when it finishes, which
//! for `INSERT … RETURNING id` is after the row with the `id` was returned.
//! When that commit fails, SQLite undoes the insert: `save()` must return
//! the error and leave the handle new. Two commits that fail here: a reader
//! that keeps its lock on a rollback-journal database past the writer's busy
//! timeout, and a deferred foreign key, which fails in every journal mode.
//! `driver_contract/save_commit_failures.rs` runs the foreign key on the
//! rollback journal and on PostgreSQL.
#![cfg(not(any(feature = "strict-postgres", feature = "strict-mysql")))]
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::future::Future;
use std::time::Duration;

use rullst_orm::{Error, Orm, RowSnapshot};

const DEADLINE: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, rullst_orm::Orm)]
#[orm(table = "commit_entries", full_row_save)]
struct Entry {
    id: i32,
    title: String,
}

#[derive(Debug, Clone, rullst_orm::Orm)]
#[orm(table = "commit_notes")]
struct Note {
    id: i32,
    title: String,
    #[sqlx(skip)]
    snapshot: RowSnapshot,
}

/// A row whose deferred foreign key is checked only at commit.
#[derive(Debug, Clone, rullst_orm::Orm)]
#[orm(table = "commit_lines", full_row_save)]
struct Line {
    id: i32,
    order_id: i32,
}

async fn within<T>(step: &str, future: impl Future<Output = T>) -> T {
    tokio::time::timeout(DEADLINE, future)
        .await
        .unwrap_or_else(|_| panic!("{step} did not finish within {DEADLINE:?}"))
}

async fn execute(sql: &str) {
    Orm::raw(sql)
        .execute()
        .await
        .unwrap_or_else(|error| panic!("{sql}: {error}"));
}

async fn row_count(table: &str) -> i64 {
    let sql = format!("SELECT COUNT(*) FROM {table}");
    let query = rullst_orm::_sqlx::query_as(rullst_orm::_sqlx::AssertSqlSafe(sql));
    let (count,): (i64,) = query
        .fetch_one(Orm::pool().expect("pool"))
        .await
        .expect("count rows");
    count
}

async fn pragma(sql: &'static str) -> String {
    let (value,): (String,) = rullst_orm::_sqlx::query_as(sql)
        .fetch_one(Orm::pool().expect("pool"))
        .await
        .unwrap_or_else(|error| panic!("{sql}: {error}"));
    value
}

fn is_locked(saved: &Result<(), Error>) -> bool {
    matches!(saved, Err(Error::DatabaseError(message)) if message.contains("database is locked"))
}

#[tokio::test(flavor = "current_thread")]
async fn an_insert_without_a_transaction_reports_a_failed_commit() {
    let database_path = std::env::temp_dir().join(format!(
        "rullst-save-commit-{}-{}.db",
        std::process::id(),
        rand::random::<u64>()
    ));
    // Two connections: the reader below keeps one, every save uses the other.
    Orm::init_with_options(
        &format!("sqlite:{}?mode=rwc", database_path.display()),
        2,
        10,
    )
    .await
    .expect("initialize SQLite");
    for sql in [
        "CREATE TABLE commit_entries (id INTEGER PRIMARY KEY AUTOINCREMENT, title TEXT NOT NULL)",
        "CREATE TABLE commit_notes (id INTEGER PRIMARY KEY AUTOINCREMENT, title TEXT NOT NULL)",
        "CREATE TABLE commit_orders (id INTEGER PRIMARY KEY)",
        "CREATE TABLE commit_lines (id INTEGER PRIMARY KEY AUTOINCREMENT, order_id INTEGER \
         NOT NULL REFERENCES commit_orders(id) DEFERRABLE INITIALLY DEFERRED)",
    ] {
        execute(sql).await;
    }
    assert_eq!(pragma("PRAGMA journal_mode").await, "delete");

    // Under the default query timeout the save has a transaction, whose
    // COMMIT reports the failure. Opted in and without a timeout it has none.
    assert_eq!(
        rullst_orm::schema::get_query_timeout(),
        Some(Duration::from_secs(30))
    );
    locked_inserts("in a transaction", 0).await;
    Orm::set_query_timeout(0);
    Orm::set_single_statement_save(true);
    locked_inserts("without a transaction", 1).await;
    assert_eq!(pragma("PRAGMA journal_mode = WAL").await, "wal");
    inserts_beside_a_wal_reader().await;
    deferred_foreign_key().await;

    Orm::pool().expect("pool").close().await;
    for suffix in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{suffix}", database_path.display()));
    }
}

/// On the rollback journal a commit needs every reader gone. A reader that
/// stays past the writer's busy timeout fails the commit of the insert.
/// Each table holds `rows` rows before, and one more after the retry.
async fn locked_inserts(case: &str, rows: i64) {
    let pool = Orm::pool().expect("pool");
    let mut reader = pool.begin().await.expect("begin the reader");
    rullst_orm::_sqlx::query("SELECT COUNT(*) FROM commit_entries")
        .fetch_all(&mut *reader)
        .await
        .expect("read under the reader's lock");
    // The pool's other connection gives up after 200 ms instead of SQLx's
    // 5 seconds.
    let mut writer = pool.acquire().await.expect("the writer's connection");
    rullst_orm::_sqlx::query("PRAGMA busy_timeout = 200")
        .execute(&mut *writer)
        .await
        .expect("shorten the busy timeout");
    drop(writer);

    let mut entry = Entry {
        id: 0,
        title: case.into(),
    };
    let entry_saved = within("the locked full-row insert", entry.save()).await;
    let mut note = Note {
        id: 0,
        title: case.into(),
        snapshot: RowSnapshot::default(),
    };
    let note_saved = within("the locked tracked insert", note.save()).await;
    reader.rollback().await.expect("end the reader");

    let stored = (
        row_count("commit_entries").await,
        row_count("commit_notes").await,
    );
    assert!(
        is_locked(&entry_saved) && is_locked(&note_saved),
        "{case}: save() must report the failed commit: full-row {entry_saved:?} with id {}, \
         tracked {note_saved:?} with id {}, rows stored {stored:?}",
        entry.id,
        note.id
    );
    assert_eq!(stored, (rows, rows), "{case}: nothing stored");
    assert_eq!((entry.id, note.id), (0, 0), "{case}: the handles stay new");
    assert!(!note.snapshot.is_tracked(), "{case}: no snapshot");

    // The handles are still new, so a retry inserts, with the `id` the
    // undone insert had returned.
    entry.save().await.expect("retry the full-row insert");
    note.save().await.expect("retry the tracked insert");
    let next = i32::try_from(rows + 1).expect("a small id");
    assert_eq!((entry.id, note.id), (next, next), "{case}");
    assert!(note.snapshot.is_tracked(), "{case}");
    let stored = (
        row_count("commit_entries").await,
        row_count("commit_notes").await,
    );
    assert_eq!(stored, (rows + 1, rows + 1), "{case}: the retry is stored");
}

/// The write-ahead log lets a commit pass a reader, so the same insert is
/// stored and reported as saved.
async fn inserts_beside_a_wal_reader() {
    let pool = Orm::pool().expect("pool");
    let mut reader = pool.begin().await.expect("begin the reader");
    rullst_orm::_sqlx::query("SELECT COUNT(*) FROM commit_entries")
        .fetch_all(&mut *reader)
        .await
        .expect("read in the reader's snapshot");
    let mut entry = Entry {
        id: 0,
        title: "beside a reader".into(),
    };
    let saved = within("the insert beside a reader", entry.save()).await;
    reader.rollback().await.expect("end the reader");
    saved.expect("insert beside a reader");
    assert_eq!(entry.id, 3);
    assert_eq!(row_count("commit_entries").await, 3);
}

/// A deferred foreign key is checked when the statement's transaction
/// commits: with no transaction, when the statement finishes.
async fn deferred_foreign_key() {
    let mut line = Line {
        id: 0,
        order_id: 404,
    };
    let saved = within("the insert without its order", line.save()).await;
    let stored = row_count("commit_lines").await;
    assert!(
        matches!(saved, Err(Error::ForeignKeyViolation { .. })),
        "save() must report the failed commit: {saved:?} with id {}, rows stored {stored}",
        line.id
    );
    assert_eq!(stored, 0, "the failed commit stored nothing");
    assert_eq!(line.id, 0, "the handle stays new");

    execute("INSERT INTO commit_orders (id) VALUES (404)").await;
    line.save().await.expect("retry with the order stored");
    assert_eq!(line.id, 1);
    assert_eq!(row_count("commit_lines").await, 1);

    // An update is read to its end already: the same check fails it.
    line.order_id = 405;
    let saved = within("the update to a missing order", line.save()).await;
    assert!(
        matches!(saved, Err(Error::ForeignKeyViolation { .. })),
        "{saved:?}"
    );
    let stored = Line::find(1).await.expect("load line").expect("line 1");
    assert_eq!(stored.order_id, 404, "the rejected update wrote nothing");
}
