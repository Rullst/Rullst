//! Cross-process lock for tests that write `Rullst.toml` in the crate directory.
//!
//! Several integration test binaries (`feature_tests`, `mail_tests`) write and
//! remove the same `Rullst.toml`. nextest runs each test in its own process, so
//! an in-process `Mutex` does not keep them apart. Creating a lock file with
//! `create_new` is atomic on every supported platform; the guard removes it on
//! drop, including when the test panics.
//!
//! The lock covers the writers only. Tests of other binaries read the same
//! file through Core while a mock is present, so a mock must hold only the
//! sections its own test reads: never `[app]` or `[database]`, which every
//! server, ORM and session test resolves.

use std::fs::OpenOptions;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub struct RullstTomlLock {
    path: PathBuf,
}

/// A holder that crashed without unwinding leaves the file behind; after this
/// long the lock is taken over so the rest of the run cannot hang.
const STALE_AFTER: Duration = Duration::from_secs(60);

pub async fn lock_rullst_toml() -> RullstTomlLock {
    let path = PathBuf::from("Rullst.toml.test-lock");
    let started = Instant::now();
    loop {
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(_) => return RullstTomlLock { path },
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                if started.elapsed() > STALE_AFTER {
                    let _ = std::fs::remove_file(&path);
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            Err(error) => panic!("cannot create {}: {error}", path.display()),
        }
    }
}

impl Drop for RullstTomlLock {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}
