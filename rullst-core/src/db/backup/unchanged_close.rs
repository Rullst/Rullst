//! Closing a SQLite connection without changing the files of its database.
//!
//! The last connection to a WAL database copies the `-wal` into the database
//! when it closes and deletes the `-wal`, also when the database is damaged,
//! and even when nothing in the `-wal` was usable. SQLite's
//! `SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE` turns both off, for a close and for a
//! connection that is dropped. SQLx has no setting for it.
//!
//! No safe way does the same on every system. `immutable` takes no lock and
//! ignores the `-wal`; a read-only connection cannot take the exclusive lock; a
//! copy opened alone does not show that the original is in use; a second
//! connection has to close too. A hard link opened instead gives the same
//! lock, but closing it writes the `-wal` into the shared file, except on Unix
//! once the link is removed, and FAT file systems have no hard links. (An empty
//! database has no page a `-wal` could be written into, so `previous` does use
//! a link to see whether one is in use.)

use libsqlite3_sys::{SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, SQLITE_OK, sqlite3_db_config};
use sqlx::sqlite::SqliteConnection;
use std::ffi::c_int;

/// Whether closing or dropping `conn` leaves its database and `-wal` as they
/// are, instead of SQLite's checkpoint and deletion.
#[allow(unsafe_code)]
pub(super) async fn set(
    conn: &mut SqliteConnection,
    leaves_files: bool,
) -> Result<(), sqlx::Error> {
    let mut handle = conn.lock_handle().await?;
    // SAFETY: `handle` locks the connection's worker thread out until it is
    // dropped, after this call, so the pointer is a live connection nobody
    // else uses. For this option `sqlite3_db_config` takes one `int` and one
    // `int *`, which may be null when the caller does not want the new value;
    // SQLite keeps neither after the call.
    let code = unsafe {
        sqlite3_db_config(
            handle.as_raw_handle().as_ptr(),
            SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE,
            c_int::from(leaves_files),
            std::ptr::null_mut::<c_int>(),
        )
    };
    if code == SQLITE_OK {
        Ok(())
    } else {
        Err(sqlx::Error::Configuration(
            format!("SQLite refused SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE (code {code})").into(),
        ))
    }
}
