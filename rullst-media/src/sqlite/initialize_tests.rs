#![allow(clippy::unwrap_used, clippy::expect_used)]
//! A failed `initialize` removes the database file it created, so it can be
//! called again (13.1), and never removes a file it did not create.

use super::{SqliteMedia, StoreConfig};
use crate::{Clock, LibraryId, MediaError, ProviderBinding, ProviderMode, Reference, SystemClock};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

fn config() -> StoreConfig {
    let binding = ProviderBinding {
        library: LibraryId::new(1).unwrap(),
        mode: ProviderMode::Offline,
        environment: Reference::new("initialize").unwrap(),
    };
    StoreConfig::testing(binding, 4).unwrap()
}

/// Fails its first reading, which `initialize` takes inside the schema
/// transaction, after the file exists.
#[derive(Clone)]
struct FailsFirst(Arc<AtomicBool>);
impl Clock for FailsFirst {
    fn now(&self) -> Result<i64, MediaError> {
        if self.0.swap(false, Ordering::SeqCst) {
            return Err(MediaError::Clock);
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
    let path = directory.path().join("media.sqlite");
    let clock = FailsFirst(Arc::new(AtomicBool::new(true)));
    let error = SqliteMedia::initialize(&path, config(), clock)
        .await
        .err()
        .unwrap();
    assert_eq!(error, MediaError::Clock);
    let left = entries(directory.path());
    assert!(left.is_empty(), "{left:?}");
    SqliteMedia::initialize(&path, config(), SystemClock)
        .await
        .unwrap()
        .close()
        .await;
    SqliteMedia::open(&path, config(), SystemClock)
        .await
        .unwrap()
        .close()
        .await;
}

#[tokio::test]
async fn initialize_never_removes_a_file_it_did_not_create() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("media.sqlite");
    write(&path, b"kept");
    let error = SqliteMedia::initialize(&path, config(), SystemClock)
        .await
        .err()
        .unwrap();
    assert_eq!(error, MediaError::Configuration);
    assert_eq!(read(&path), b"kept");
}
