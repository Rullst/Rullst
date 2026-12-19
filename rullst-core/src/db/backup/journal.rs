//! Journal mode of a snapshot's source, of a database a restore replaces and
//! of the database it installs.
//!
//! `VACUUM INTO` writes its copy in rollback-journal mode, whatever the mode
//! of the database it reads. A backup therefore records the source's mode
//! (`PRAGMA journal_mode`) in its metadata, and a restore puts a database
//! that was in WAL mode back in WAL mode before installing it. WAL is the one
//! mode SQLite keeps in the file (bytes 18 and 19 of its header are 2); the
//! other modes are chosen by each connection and need nothing here.
//!
//! The header of the database being replaced also tells a restore whether its
//! in-use check can work: in WAL mode every open connection holds a lock the
//! check sees; in rollback-journal mode an idle connection holds none.

use super::SqliteBackupError;
use super::snapshot::SQLITE_MAGIC;
use std::io::Read as _;
use std::path::Path;

/// What the first bytes of a file say about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FileMode {
    /// A SQLite database in WAL mode.
    Wal,
    /// A SQLite database in rollback-journal mode, or an empty file (which
    /// SQLite opens as an empty database in that mode).
    Rollback,
    /// Not a database SQLite can open (another file, or a damaged header).
    NotDatabase,
}

/// Classifies the first 20 bytes (or fewer) of a file.
pub(super) fn mode_of_header(header: &[u8]) -> FileMode {
    if header.is_empty() {
        return FileMode::Rollback;
    }
    let (Some(write), Some(read)) = (header.get(18), header.get(19)) else {
        return FileMode::NotDatabase;
    };
    if !header.starts_with(SQLITE_MAGIC) {
        return FileMode::NotDatabase;
    }
    match (write, read) {
        (2, 2) => FileMode::Wal,
        (1 | 2, 1 | 2) => FileMode::Rollback,
        _ => FileMode::NotDatabase,
    }
}

/// Reads the mode of the file at `path`, off the runtime threads.
pub(super) async fn file_mode(path: &Path) -> Result<FileMode, SqliteBackupError> {
    let path = path.to_path_buf();
    tokio::task::spawn_blocking(move || {
        let mut header = Vec::with_capacity(20);
        std::fs::File::open(&path)?
            .take(20)
            .read_to_end(&mut header)?;
        Ok(mode_of_header(&header))
    })
    .await
    .map_err(|error| SqliteBackupError::Io(format!("header task failed: {error}")))?
    .map_err(|error: std::io::Error| {
        SqliteBackupError::Io(format!("read the database header: {error}"))
    })
}

/// `PRAGMA journal_mode` as recorded in backup metadata: lowercase ASCII.
pub(super) fn normalize(mode: &str) -> String {
    mode.trim().to_ascii_lowercase()
}

/// Whether a recorded journal mode is WAL.
pub(super) fn is_wal(mode: &str) -> bool {
    normalize(mode) == "wal"
}

/// Puts the staged database in WAL mode and checks its header says so.
///
/// Closing the only connection checkpoints and removes the staged file's
/// `-wal` and `-shm`; any left behind are removed, so none is ever renamed
/// beside the restored database.
#[cfg(any(
    feature = "strict-sqlite",
    feature = "drivers-all",
    feature = "queue-sqlite"
))]
pub(super) async fn switch_to_wal(staged: &Path) -> Result<(), SqliteBackupError> {
    use sqlx::Connection as _;
    use sqlx::sqlite::{SqliteConnectOptions, SqliteConnection, SqliteJournalMode};

    let failed = |detail: String| {
        SqliteBackupError::Database(format!(
            "could not put the restored database in WAL mode: {detail}"
        ))
    };
    let options = SqliteConnectOptions::new()
        .filename(staged)
        .journal_mode(SqliteJournalMode::Wal);
    let mut conn = SqliteConnection::connect_with(&options)
        .await
        .map_err(|error| failed(error.to_string()))?;
    let mode: Result<String, sqlx::Error> = sqlx::query_scalar("PRAGMA journal_mode")
        .fetch_one(&mut conn)
        .await;
    conn.close()
        .await
        .map_err(|error| failed(error.to_string()))?;
    let mode = mode.map_err(|error| failed(error.to_string()))?;
    if !is_wal(&mode) {
        return Err(failed(format!("SQLite kept journal mode `{mode}`")));
    }

    let staged = staged.to_path_buf();
    tokio::task::spawn_blocking(move || {
        for suffix in ["-wal", "-shm"] {
            match std::fs::remove_file(super::restore::with_suffix(&staged, suffix)) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                    return Err(format!("remove the staged `{suffix}` file: {error}"));
                }
                _ => {}
            }
        }
        let mut header = Vec::with_capacity(20);
        let mut file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&staged)
            .map_err(|error| error.to_string())?;
        (&mut file)
            .take(20)
            .read_to_end(&mut header)
            .map_err(|error| error.to_string())?;
        if mode_of_header(&header) != FileMode::Wal {
            return Err("the file header does not record WAL mode".to_string());
        }
        file.sync_all().map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| failed(error.to_string()))?
    .map_err(failed)
}

/// Without a SQLite driver a restore stops at its integrity check, before
/// the journal mode is set.
#[cfg(not(any(
    feature = "strict-sqlite",
    feature = "drivers-all",
    feature = "queue-sqlite"
)))]
#[cfg_attr(mutants, mutants::skip)]
pub(super) async fn switch_to_wal(_staged: &Path) -> Result<(), SqliteBackupError> {
    Err(SqliteBackupError::UnsupportedDriver(
        "sqlite driver is not enabled in this build".to_string(),
    ))
}
