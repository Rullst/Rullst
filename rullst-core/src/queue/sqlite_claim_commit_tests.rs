//! A SQLite claim whose commit fails is an error, and the job stays pending.
//!
//! Outside a transaction SQLite commits `UPDATE … RETURNING` when the
//! statement finishes, after it returned the claimed row. On a rollback
//! journal (SQLite's default) the commit waits for every reader to finish;
//! a reader that keeps its shared lock past the writer's busy timeout fails
//! the commit and SQLite undoes the claim. The claim must then report that
//! failure instead of handing the job to a worker.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::worker::Worker;
use super::{Queue, QueueDriver, QueueError, SqliteDriver, test_support};
use sqlx::sqlite::{SqliteConnectOptions, SqliteConnection, SqlitePoolOptions};
use sqlx::{Connection, SqlitePool};
use std::future::Future;
use std::str::FromStr;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

const DEADLINE: Duration = Duration::from_secs(10);

async fn within<T>(step: &str, future: impl Future<Output = T>) -> T {
    tokio::time::timeout(DEADLINE, future)
        .await
        .unwrap_or_else(|_| panic!("{step} did not finish within {DEADLINE:?}"))
}

/// A queue in a file database whose single connection waits 200 ms for a
/// lock instead of SQLx's 5 seconds.
async fn file_queue() -> (tempfile::TempDir, String, SqliteDriver) {
    let directory = tempfile::tempdir().unwrap();
    let url = format!(
        "sqlite://{}?mode=rwc",
        directory.path().join("queue.sqlite").display()
    );
    let mut driver = SqliteDriver::new(url.as_str()).await.unwrap();
    driver.pool.close().await;
    let options = SqliteConnectOptions::from_str(&url)
        .unwrap()
        .busy_timeout(Duration::from_millis(200));
    driver.pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
        .unwrap();
    let (journal,): (String,) = sqlx::query_as("PRAGMA journal_mode")
        .fetch_one(&driver.pool)
        .await
        .unwrap();
    assert_eq!(
        journal, "delete",
        "the claim must commit to a rollback journal"
    );
    (directory, url, driver)
}

/// Opens a read transaction on another connection, which holds a shared lock
/// on the database until it ends.
async fn begin_reader(url: &str) -> SqliteConnection {
    let mut reader = SqliteConnection::connect(url).await.unwrap();
    sqlx::query("BEGIN").execute(&mut reader).await.unwrap();
    sqlx::query("SELECT COUNT(*) FROM rullst_jobs")
        .fetch_all(&mut reader)
        .await
        .unwrap();
    reader
}

async fn end_reader(mut reader: SqliteConnection) {
    sqlx::query("ROLLBACK").execute(&mut reader).await.unwrap();
    reader.close().await.unwrap();
}

async fn stored(pool: &SqlitePool, id: &str) -> Option<(String, i64)> {
    sqlx::query_as("SELECT status, attempts FROM rullst_jobs WHERE id = ?")
        .bind(id)
        .fetch_optional(pool)
        .await
        .unwrap()
}

/// Whether `error` is the write whose message starts with `operation`,
/// failed on the reader's lock.
fn is_locked(error: &QueueError, operation: &str) -> bool {
    matches!(error, QueueError::Driver(message)
        if message.starts_with(operation) && message.contains("database is locked"))
}

const CLAIM: &str = "Failed to pop job: ";
/// The worker recovers stalled leases when it starts, and that write cannot
/// commit beside the reader either.
const RECOVERY: &str = "Failed to recover stalled jobs: ";

#[tokio::test]
async fn a_claim_whose_commit_fails_is_an_error_and_leaves_the_job_pending() {
    let (_directory, url, driver) = file_queue().await;
    driver.push("receipt", "send_receipt", "{}").await.unwrap();

    let reader = begin_reader(&url).await;
    let claimed = within(
        "the locked claim",
        driver.pop_with_lease(Duration::from_secs(60)),
    )
    .await;
    end_reader(reader).await;

    let row = stored(&driver.pool, "receipt").await;
    match &claimed {
        Err(error) => assert!(is_locked(error, CLAIM), "{error:?}"),
        Ok(job) => panic!(
            "the claim must report its failed commit, returned {job:?} while the row is {row:?}"
        ),
    }
    assert_eq!(row, Some(("pending".to_string(), 0)));

    // Nothing was claimed, so the next claim gets the first attempt number,
    // and that attempt fences the job.
    let job = driver
        .pop_with_lease(Duration::from_secs(60))
        .await
        .unwrap()
        .unwrap();
    assert_eq!((job.id.as_str(), job.attempts), ("receipt", 1));
    assert_eq!(
        stored(&driver.pool, "receipt").await,
        Some(("processing".to_string(), 1))
    );
    driver.mark_complete_attempt("receipt", 1).await.unwrap();
    assert_eq!(stored(&driver.pool, "receipt").await, None);
}

#[tokio::test]
async fn a_worker_runs_a_job_once_after_its_claims_failed_to_commit() {
    let (_directory, url, driver) = file_queue().await;
    driver.push("receipt", "send_receipt", "{}").await.unwrap();
    let pool = driver.pool.clone();
    let queue = Queue::custom(Box::new(driver));
    let runs = Arc::new(AtomicUsize::new(0));
    let mut worker = Worker::new(&queue).poll_interval(10);
    let counter = Arc::clone(&runs);
    worker.register("send_receipt", move |_| {
        let counter = Arc::clone(&counter);
        async move {
            counter.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
    });

    let reader = begin_reader(&url).await;
    let mut handle = worker.run().unwrap();
    // Each failed claim is reported and the worker polls again.
    let mut failed_claims = 0;
    while failed_claims < 2 {
        let error = test_support::next_error(&mut handle).await.unwrap();
        if is_locked(&error, CLAIM) {
            failed_claims += 1;
        } else {
            assert!(
                is_locked(&error, RECOVERY),
                "{error:?} after {} handler runs",
                runs.load(Ordering::SeqCst)
            );
        }
    }
    assert_eq!(runs.load(Ordering::SeqCst), 0, "no claim was committed");
    end_reader(reader).await;

    within("the job after the reader ended", async {
        while stored(&pool, "receipt").await.is_some() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await;
    // Claims that failed after the two above, before the reader ended.
    while let Some(error) = handle.try_next_error() {
        assert!(is_locked(&error, CLAIM), "{error:?}");
    }
    test_support::shut_down(handle).await.unwrap();
    assert_eq!(runs.load(Ordering::SeqCst), 1);
}
