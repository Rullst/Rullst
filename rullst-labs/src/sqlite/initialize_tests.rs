#![allow(clippy::unwrap_used, clippy::expect_used)]
//! A failed `initialize` removes the database file it created, so it can be
//! called again (13.1), and never removes a file it did not create.

use super::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

fn config() -> StoreConfig {
    StoreConfig::new(
        Reference::new("initialize").unwrap(),
        10,
        4,
        ExecutionProfile::Simulation,
    )
    .unwrap()
}

fn key() -> ContentKey {
    ContentKey::new([3; 32]).unwrap()
}

/// Fails its first reading, which `initialize` takes inside the schema
/// transaction, after the file exists.
#[derive(Clone)]
struct FailsFirst(Arc<AtomicBool>);
impl Clock for FailsFirst {
    fn now(&self) -> Result<i64, Error> {
        if self.0.swap(false, Ordering::SeqCst) {
            return Err(Error::Clock);
        }
        SystemClock.now()
    }
}

/// The names in `directory`; plain functions keep blocking file calls out of
/// the async tests.
fn entries(directory: &std::path::Path) -> Vec<std::ffi::OsString> {
    std::fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect()
}

fn write(path: &std::path::Path, bytes: &[u8]) {
    std::fs::write(path, bytes).unwrap();
}

fn read(path: &std::path::Path) -> Vec<u8> {
    std::fs::read(path).unwrap()
}

#[tokio::test]
async fn a_failed_initialize_removes_the_file_it_created() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("labs.sqlite");
    let clock = FailsFirst(Arc::new(AtomicBool::new(true)));
    let error = SqliteLabs::initialize(&path, config(), key(), clock)
        .await
        .err()
        .unwrap();
    assert!(matches!(error, Error::Clock), "{error:?}");
    let left = entries(directory.path());
    assert!(left.is_empty(), "{left:?}");
    SqliteLabs::initialize(&path, config(), key(), SystemClock)
        .await
        .unwrap()
        .close()
        .await;
    SqliteLabs::open(&path, config(), key(), SystemClock)
        .await
        .unwrap()
        .close()
        .await;
}

#[tokio::test]
async fn initialize_never_removes_a_file_it_did_not_create() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("labs.sqlite");
    write(&path, b"kept");
    let error = SqliteLabs::initialize(&path, config(), key(), SystemClock)
        .await
        .err()
        .unwrap();
    assert!(matches!(error, Error::Configuration), "{error:?}");
    assert_eq!(read(&path), b"kept");
}
