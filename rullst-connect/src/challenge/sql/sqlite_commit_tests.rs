//! A SQLite consumption whose commit fails is an error and consumes nothing.
//!
//! Outside a transaction SQLite commits `DELETE … RETURNING` when the
//! statement finishes, after it returned the row. On a rollback journal
//! (SQLite's default) the commit waits for every reader to finish; a reader
//! that keeps its shared lock past the busy timeout fails the commit, and
//! SQLite undoes the delete. Returning the challenge then would let the same
//! challenge be consumed again.

use super::*;
use sqlx::Connection;
use sqlx::sqlite::{SqliteConnectOptions, SqliteConnection, SqliteJournalMode, SqlitePoolOptions};
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const STATE: &str = "s1234567890123456789012345678901";
const VERIFIER: &str = "v123456789012345678901234567890123456789012";
const NOW: u64 = 1_800_000_000;
const DEADLINE: Duration = Duration::from_secs(10);

struct TemporaryDatabase(PathBuf);

impl TemporaryDatabase {
    fn new() -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        Self(std::env::temp_dir().join(format!(
            "rullst-connect-challenge-commit-{}-{nonce}.sqlite",
            std::process::id()
        )))
    }
}

impl Drop for TemporaryDatabase {
    fn drop(&mut self) {
        for suffix in ["", "-journal", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", self.0.display()));
        }
    }
}

fn challenge() -> LoginChallenge {
    LoginChallenge::new("github", STATE, None, VERIFIER, None, NOW, NOW + 600).unwrap()
}

#[tokio::test]
async fn a_consumption_whose_commit_fails_is_an_error_and_consumes_nothing() {
    let database = TemporaryDatabase::new();
    // The store's only connection waits 200 ms for a lock instead of SQLx's
    // 5 seconds.
    let options = SqliteConnectOptions::new()
        .filename(&database.0)
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Delete)
        .busy_timeout(Duration::from_millis(200));
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options.clone())
        .await
        .unwrap();
    let store = SqlChallengeStore::open(pool.clone(), 8).await.unwrap();
    let id = store.save(&challenge()).await.unwrap();

    let mut reader = SqliteConnection::connect_with(&options).await.unwrap();
    sqlx::query("BEGIN").execute(&mut reader).await.unwrap();
    sqlx::query("SELECT COUNT(*) FROM rullst_connect_login_challenges")
        .fetch_all(&mut reader)
        .await
        .unwrap();
    let removed = tokio::time::timeout(DEADLINE, store.remove(&id))
        .await
        .expect("the locked consumption finishes");
    sqlx::query("ROLLBACK").execute(&mut reader).await.unwrap();
    reader.close().await.unwrap();

    let stored = store.count().await.unwrap();
    assert_eq!(
        removed,
        Err(ChallengeError::StorageUnavailable("consume challenge")),
        "the failed commit must be reported; {stored} challenge(s) still stored"
    );
    assert_eq!(stored, 1, "the failed commit consumed nothing");

    // The challenge is handed out exactly once in total.
    assert_eq!(store.take(&id, NOW).await, Ok(challenge()));
    assert_eq!(store.take(&id, NOW).await, Err(ChallengeError::NotFound));
    assert_eq!(store.count().await.unwrap(), 0);
    pool.close().await;
}
