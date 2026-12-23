//! What a restore checks and keeps of the database it replaces.
//!
//! Before replacing an existing database, a restore opens it with an
//! exclusive lock (`locking_mode = EXCLUSIVE`, `BEGIN EXCLUSIVE`, one second
//! of busy timeout). A connection that holds the database open in WAL mode,
//! or that is inside a transaction, keeps that lock from being taken: the
//! restore then fails with [`SqliteBackupError::DatabaseInUse`] and changes
//! nothing. An idle connection in rollback-journal mode holds no lock and
//! cannot be seen.
//!
//! The safety copy, `<target>.pre-restore-<UTC time>-<id>.bak`, never
//! overwrites an existing file. While the lock is held, `VACUUM INTO` writes
//! every committed transaction (those still in `-wal` included) into that one
//! file. When SQLite cannot read the database (not a SQLite file, a damaged
//! one), the files are copied unchanged instead: the database to the `.bak`
//! name and each `-wal`, `-shm` or `-journal` file beside it under the same
//! name plus its suffix, so SQLite applies them when it opens the copy.
//!
//! The `.bak` name is given last, to a complete and synced file. A process
//! killed before that leaves `….bak.partial`, or sidecar files without their
//! `.bak`, which can be deleted.

use super::SqliteBackupError;
use super::install::{InstallFs as _, RealFs};
use super::restore::{SIDECARS, restore_parent_dir, with_suffix};
use super::snapshot::compact_utc_stamp;
use sqlx::Connection as _;
use sqlx::sqlite::{SqliteConnectOptions, SqliteConnection, SqliteLockingMode};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Ends the name of a copy that is still being written.
const PARTIAL: &str = ".partial";

/// The copy kept of a replaced database.
pub(super) struct PreviousCopy {
    pub(super) path: PathBuf,
    /// Unchanged files, because SQLite could not read the database.
    pub(super) raw: bool,
}

/// Refuses a database another connection holds open and, when `keep`, keeps
/// a copy of it. `target` exists.
pub(super) async fn secure(
    target: &Path,
    keep: bool,
) -> Result<Option<PreviousCopy>, SqliteBackupError> {
    let copy = copy_path(target);
    match lock(target).await {
        Lock::InUse => Err(SqliteBackupError::DatabaseInUse(
            target.to_string_lossy().into_owned(),
        )),
        // Copied before the connection closes: closing may let SQLite delete
        // a `-wal` it found nothing valid in.
        Lock::Unreadable(conn) => {
            let kept = if keep {
                copy_raw(target, &copy).await.map(|()| Some(raw(copy)))
            } else {
                Ok(None)
            };
            if let Some(conn) = conn {
                let _ = conn.close().await;
            }
            kept
        }
        Lock::Held(mut conn) => {
            let kept = if !keep {
                Ok(None)
            } else if vacuum_into(&mut conn, target, &copy).await.is_ok() {
                Ok(Some(PreviousCopy {
                    path: copy,
                    raw: false,
                }))
            } else {
                // Damaged beyond its first page: copy the files while the
                // lock keeps every other connection out.
                copy_raw(target, &copy).await.map(|()| Some(raw(copy)))
            };
            // Closing checkpoints and removes the old `-wal`.
            let _ = conn.close().await;
            kept
        }
    }
}

fn raw(path: PathBuf) -> PreviousCopy {
    PreviousCopy { path, raw: true }
}

/// `<target>.pre-restore-<UTC time>-<id>.bak`, a name no earlier copy has.
fn copy_path(target: &Path) -> PathBuf {
    let id = uuid::Uuid::new_v4().simple().to_string();
    let stamp = compact_utc_stamp(&crate::rfc3339::format_utc(
        jiff::Timestamp::now(),
        crate::rfc3339::Fraction::Millis,
    ));
    let short_id = id.get(..8).unwrap_or(&id);
    with_suffix(target, &format!(".pre-restore-{stamp}-{short_id}.bak"))
}

enum Lock {
    /// The exclusive lock is held until the connection closes.
    Held(SqliteConnection),
    /// Another connection holds the database open.
    InUse,
    /// Not a database SQLite can read (nothing can hold it open); the
    /// connection, if one was opened, is still open.
    Unreadable(Option<SqliteConnection>),
}

/// Opens `target` and takes SQLite's exclusive lock on it.
async fn lock(target: &Path) -> Lock {
    let options = SqliteConnectOptions::new()
        .filename(target)
        .locking_mode(SqliteLockingMode::Exclusive)
        .busy_timeout(Duration::from_secs(1));
    let locked = match SqliteConnection::connect_with(&options).await {
        Ok(mut conn) => match sqlx::raw_sql("BEGIN EXCLUSIVE; COMMIT")
            .execute(&mut conn)
            .await
        {
            Ok(_) => Ok(conn),
            Err(error) => Err((Some(conn), error)),
        },
        Err(error) => Err((None, error)),
    };
    match locked {
        Ok(conn) => Lock::Held(conn),
        Err((conn, error)) if in_use(&error) => {
            if let Some(conn) = conn {
                let _ = conn.close().await;
            }
            Lock::InUse
        }
        Err((conn, _)) => Lock::Unreadable(conn),
    }
}

/// `SQLITE_BUSY` or `SQLITE_LOCKED`, extended codes included.
fn in_use(error: &sqlx::Error) -> bool {
    let sqlx::Error::Database(error) = error else {
        return false;
    };
    error
        .code()
        .and_then(|code| code.parse::<i32>().ok())
        .is_some_and(|code| matches!(code & 0xff, 5 | 6))
}

/// `VACUUM INTO` a new, empty, owner-only file, which SQLite accepts and
/// never overwrites once written; then the target's permissions. A failed
/// `VACUUM INTO` removes the file it created, and nothing else.
pub(super) async fn vacuum_into(
    conn: &mut SqliteConnection,
    target: &Path,
    copy: &Path,
) -> Result<(), SqliteBackupError> {
    let partial = with_suffix(copy, PARTIAL);
    let path = partial
        .to_str()
        .ok_or_else(|| SqliteBackupError::Io("safety copy path is not valid UTF-8".to_string()))?;
    let empty = partial.clone();
    blocking(move || create_private(&empty).map(drop)).await?;
    if let Err(error) = sqlx::query("VACUUM INTO ?")
        .bind(path)
        .execute(&mut *conn)
        .await
    {
        let _ = tokio::fs::remove_file(&partial).await;
        return Err(SqliteBackupError::Database(error.to_string()));
    }
    let published = copy.to_path_buf();
    let (target, written, copy) = (target.to_path_buf(), partial.clone(), published.clone());
    let finished = blocking(move || {
        finish_copy(&target, &written)?;
        publish(&written, &copy)
    })
    .await;
    if finished.is_err() {
        let _ = tokio::fs::remove_file(&partial).await;
        // Only the directory sync failed: the unchanged copy the caller makes
        // next puts the old `-wal` beside this name, where it would belong to
        // another file.
        let _ = tokio::fs::remove_file(&published).await;
    }
    finished
}

/// Makes the written copy durable, then gives it the target's permissions.
fn finish_copy(target: &Path, copy: &Path) -> std::io::Result<()> {
    // Opened for writing: Windows refuses to flush a read-only handle.
    std::fs::OpenOptions::new()
        .write(true)
        .open(copy)?
        .sync_all()?;
    std::fs::set_permissions(copy, std::fs::metadata(target)?.permissions())
}

/// Gives a complete copy its final name.
fn publish(partial: &Path, copy: &Path) -> std::io::Result<()> {
    std::fs::rename(partial, copy)?;
    RealFs.sync_dir(restore_parent_dir(copy))
}

/// Copies the database and its sidecar files, byte for byte, to new files.
async fn copy_raw(target: &Path, copy: &Path) -> Result<(), SqliteBackupError> {
    let (target, copy) = (target.to_path_buf(), copy.to_path_buf());
    blocking(move || copy_files(&target, &copy)).await
}

/// The database comes last, so the `.bak` name means that all are there.
pub(super) fn copy_files(target: &Path, copy: &Path) -> std::io::Result<()> {
    for suffix in SIDECARS {
        let from = with_suffix(target, suffix);
        if from.exists() {
            copy_new(&from, &with_suffix(copy, suffix))?;
        }
    }
    let partial = with_suffix(copy, PARTIAL);
    let finished = copy_new(target, &partial).and_then(|()| publish(&partial, copy));
    if finished.is_err() {
        let _ = std::fs::remove_file(&partial);
    }
    finished
}

/// A new owner-only file; fails if anything exists at `path`.
fn create_private(path: &Path) -> std::io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

/// Copies `from` into a new file at `to`, then gives it `from`'s permissions,
/// so the copy is never more readable than the original.
fn copy_new(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut source = std::fs::File::open(from)?;
    let permissions = source.metadata()?.permissions();
    let mut destination = create_private(to)?;
    std::io::copy(&mut source, &mut destination)?;
    destination.sync_all()?;
    std::fs::set_permissions(to, permissions)
}

async fn blocking(
    work: impl FnOnce() -> std::io::Result<()> + Send + 'static,
) -> Result<(), SqliteBackupError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| SqliteBackupError::Io(format!("safety copy task failed: {error}")))?
        .map_err(|error| SqliteBackupError::Io(format!("keep previous database: {error}")))
}
