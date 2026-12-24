//! A restore that fails leaves the files of a database SQLite cannot read as
//! it found them, `-wal` and `-journal` included.

use super::previous::secure;
use super::*;
use sqlx::Connection as _;
use sqlx::sqlite::{SqliteConnectOptions, SqliteConnection};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

fn sidecar(path: &Path, suffix: &str) -> PathBuf {
    super::restore::with_suffix(path, suffix)
}

async fn run(conn: &mut SqliteConnection, statements: &[&'static str]) {
    for statement in statements {
        sqlx::query(*statement).execute(&mut *conn).await.unwrap();
    }
}

async fn open(path: &Path) -> SqliteConnection {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true);
    SqliteConnection::connect_with(&options).await.unwrap()
}

/// Every file of a directory with its bytes.
fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            (name, std::fs::read(path).unwrap())
        })
        .collect()
}

/// What is wrong with the database being replaced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Damage {
    /// Neither the file nor what is beside it was written by SQLite.
    Garbage,
    /// No header; the `-wal` holds a committed row and no first page.
    Header,
    /// No header, but the `-wal` holds the first page.
    HeaderInWal,
    /// The header is fine; the pages after the first are not.
    LaterPages,
    /// The file is empty and its `-wal` holds everything.
    Emptied,
}

const EVERY: [Damage; 5] = [
    Damage::Garbage,
    Damage::Header,
    Damage::HeaderInWal,
    Damage::LaterPages,
    Damage::Emptied,
];

/// Writes the damaged database at `target`, with a `-wal` as a killed
/// application leaves it.
async fn damaged(root: &Path, target: &Path, damage: Damage) {
    if damage == Damage::Garbage {
        std::fs::write(target, b"this file is not a database").unwrap();
        std::fs::write(sidecar(target, "-wal"), b"wal bytes").unwrap();
        std::fs::write(sidecar(target, "-journal"), b"journal bytes").unwrap();
        return;
    }
    let live = root.join("live.db");
    let mut conn = open(&live).await;
    run(
        &mut conn,
        &[
            "PRAGMA journal_mode = WAL",
            "PRAGMA wal_autocheckpoint = 0",
            "CREATE TABLE orders (id INTEGER PRIMARY KEY)",
            "INSERT INTO orders (id) VALUES (1)",
        ],
    )
    .await;
    if matches!(damage, Damage::Header | Damage::LaterPages) {
        run(&mut conn, &["PRAGMA wal_checkpoint(TRUNCATE)"]).await;
    }
    run(&mut conn, &["INSERT INTO orders (id) VALUES (2)"]).await;
    let mut bytes = std::fs::read(&live).unwrap();
    std::fs::copy(sidecar(&live, "-wal"), sidecar(target, "-wal")).unwrap();
    conn.close().await.unwrap();
    std::fs::remove_file(&live).unwrap();
    match damage {
        Damage::Header | Damage::HeaderInWal => bytes[..100].fill(0xAA),
        Damage::LaterPages => {
            // A second table whose pages are not in the `-wal`.
            let mut conn = open(&live).await;
            run(
                &mut conn,
                &[
                    "PRAGMA journal_mode = WAL",
                    "CREATE TABLE orders (id INTEGER PRIMARY KEY)",
                    "CREATE TABLE payloads (body BLOB NOT NULL)",
                    "INSERT INTO payloads (body) VALUES (randomblob(30000))",
                    "PRAGMA wal_checkpoint(TRUNCATE)",
                    "PRAGMA wal_autocheckpoint = 0",
                    "INSERT INTO orders (id) VALUES (2)",
                ],
            )
            .await;
            bytes = std::fs::read(&live).unwrap();
            std::fs::copy(sidecar(&live, "-wal"), sidecar(target, "-wal")).unwrap();
            conn.close().await.unwrap();
            std::fs::remove_file(&live).unwrap();
            let page_size = usize::from(u16::from_be_bytes([bytes[16], bytes[17]]));
            bytes[page_size..].fill(0xAA);
        }
        Damage::Emptied => bytes.clear(),
        Damage::Garbage => unreachable!(),
    }
    std::fs::write(target, bytes).unwrap();
}

/// A manager holding one snapshot, in `root/backups`.
async fn manager_with_snapshot(root: &Path) -> (SqliteBackupManager, String) {
    let source = root.join("source.db");
    let mut conn = open(&source).await;
    run(&mut conn, &["CREATE TABLE marker (value TEXT NOT NULL)"]).await;
    conn.close().await.unwrap();
    let manager = SqliteBackupManager::new(
        Storage::local(root.join("backups").to_string_lossy()),
        SqliteBackupConfig::new().with_staging_dir(root.join("staging")),
    )
    .unwrap();
    let key = manager
        .backup_sqlite_file(&source)
        .await
        .unwrap()
        .object_key;
    (manager, key)
}

fn force() -> SqliteRestoreOptions {
    SqliteRestoreOptions::new()
        .with_overwrite_existing(true)
        .with_application_stopped(true)
}

/// The name is so long that the safety copy's does not fit in the 255
/// characters a file name can have, while the sidecar files' names do.
#[tokio::test]
async fn a_failed_safety_copy_leaves_every_file_as_it_was() {
    let root = super::tests::temp_dir("preserved-copy-fails");
    let (manager, key) = manager_with_snapshot(&root).await;
    for damage in EVERY {
        let data = root.join(format!("{damage:?}"));
        std::fs::create_dir_all(&data).unwrap();
        let target = data.join(format!("{}.db", "x".repeat(235)));
        damaged(&root, &target, damage).await;
        let before = files(&data);

        let result = manager.restore_key(&key, &target, &force()).await;

        assert!(
            matches!(result, Err(SqliteBackupError::Io(_))),
            "{damage:?}: {result:?}"
        );
        assert!(files(&data) == before, "{damage:?} changed the files");
    }
    let _ = std::fs::remove_dir_all(root);
}

/// The copy fails after its first file: what it wrote is removed, and the
/// originals stay.
#[tokio::test]
async fn an_unfinished_safety_copy_is_removed() {
    let root = super::tests::temp_dir("preserved-partial");
    for damage in EVERY {
        let data = root.join(format!("{damage:?}"));
        std::fs::create_dir_all(&data).unwrap();
        let target = data.join("app.db");
        damaged(&root, &target, damage).await;
        // Copied after the `-wal`, and not a file.
        let obstacle = sidecar(&target, "-shm");
        std::fs::create_dir(&obstacle).unwrap();

        assert!(secure(&target, true).await.is_err(), "{damage:?}");

        std::fs::remove_dir(&obstacle).unwrap();
        let names: Vec<String> = files(&data).into_keys().collect();
        let mut expected = vec!["app.db", "app.db-wal"];
        if damage == Damage::Garbage {
            expected.insert(1, "app.db-journal");
        }
        assert_eq!(names, expected, "{damage:?}");
    }
    let _ = std::fs::remove_dir_all(root);
}

/// Without a safety copy the restore can still fail later, when it renames
/// the files.
#[tokio::test]
async fn examining_an_unreadable_database_keeps_its_wal() {
    let root = super::tests::temp_dir("preserved-no-copy");
    for damage in [Damage::Garbage, Damage::Header, Damage::Emptied] {
        let data = root.join(format!("{damage:?}"));
        std::fs::create_dir_all(&data).unwrap();
        let target = data.join("app.db");
        damaged(&root, &target, damage).await;
        let _ = std::fs::remove_file(sidecar(&target, "-journal"));
        let before = files(&data);

        assert!(secure(&target, false).await.unwrap().is_none());

        assert!(files(&data) == before, "{damage:?} changed the files");
    }
    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn the_unchanged_copy_holds_every_file() {
    let root = super::tests::temp_dir("preserved-copy");
    let (manager, key) = manager_with_snapshot(&root).await;
    for damage in EVERY {
        let data = root.join(format!("{damage:?}"));
        std::fs::create_dir_all(&data).unwrap();
        let target = data.join("app.db");
        damaged(&root, &target, damage).await;
        let before = files(&data);

        let report = manager.restore_key(&key, &target, &force()).await.unwrap();

        assert!(report.previous_backup_is_raw, "{damage:?}");
        let copy = report.previous_backup_path.unwrap();
        let copy = copy.file_name().unwrap().to_string_lossy().into_owned();
        let mut after = files(&data);
        assert!(after.remove("app.db").unwrap().starts_with(b"SQLite"));
        let expected: BTreeMap<_, _> = before
            .into_iter()
            .map(|(name, bytes)| (name.replacen("app.db", &copy, 1), bytes))
            .collect();
        assert!(after == expected, "{damage:?}: {:?}", after.keys());
    }
    let _ = std::fs::remove_dir_all(root);
}

/// An application in WAL mode keeps its lock when the file's header is
/// damaged behind its back. The copy made before the check is removed.
#[tokio::test]
async fn a_damaged_database_in_use_is_refused_and_not_copied() {
    let root = super::tests::temp_dir("preserved-in-use");
    let target = root.join("app.db");
    let mut app = open(&target).await;
    run(
        &mut app,
        &[
            "PRAGMA journal_mode = WAL",
            "CREATE TABLE orders (id INTEGER PRIMARY KEY)",
            "PRAGMA wal_checkpoint(TRUNCATE)",
            "INSERT INTO orders (id) VALUES (1)",
        ],
    )
    .await;
    let mut bytes = std::fs::read(&target).unwrap();
    bytes[..16].fill(0xAA);
    std::fs::write(&target, &bytes).unwrap();
    let names = |dir: &Path| files(dir).into_keys().collect::<Vec<_>>();
    let before = names(&root);

    for keep in [true, false] {
        let result = secure(&target, keep).await;
        assert!(
            matches!(result, Err(SqliteBackupError::DatabaseInUse(_))),
            "keep: {keep}"
        );
        assert_eq!(names(&root), before);
    }
    drop(app);
    tokio::time::sleep(Duration::from_millis(100)).await;
    let _ = std::fs::remove_dir_all(root);
}

/// Checks that a restore refuses `target`, which `app` holds open, with and
/// without a safety copy, and changes and leaves nothing.
async fn refused_as_in_use(root: &Path, target: &Path) {
    let names = |dir: &Path| files(dir).into_keys().collect::<Vec<_>>();
    assert_eq!(std::fs::metadata(target).unwrap().len(), 0);
    let before = names(root);
    for keep in [true, false] {
        let result = secure(target, keep).await;
        assert!(
            matches!(result, Err(SqliteBackupError::DatabaseInUse(_))),
            "keep: {keep}"
        );
        assert_eq!(names(root), before, "keep: {keep}");
        assert_eq!(std::fs::metadata(target).unwrap().len(), 0);
    }
}

/// The first transaction of a new database: its file is still empty.
#[tokio::test]
async fn an_empty_database_in_its_first_transaction_is_in_use() {
    let root = super::tests::temp_dir("preserved-first-transaction");
    let target = root.join("app.db");
    let mut app = open(&target).await;
    run(
        &mut app,
        &[
            "BEGIN IMMEDIATE",
            "CREATE TABLE orders (id INTEGER PRIMARY KEY)",
        ],
    )
    .await;
    assert!(sidecar(&target, "-journal").exists());

    refused_as_in_use(&root, &target).await;

    run(&mut app, &["COMMIT", "INSERT INTO orders (id) VALUES (1)"]).await;
    app.close().await.unwrap();
    let _ = std::fs::remove_dir_all(root);
}

/// A database emptied behind the application's back.
#[tokio::test]
async fn an_emptied_wal_database_with_an_application_is_in_use() {
    let root = super::tests::temp_dir("preserved-emptied-in-use");
    let target = root.join("app.db");
    let mut app = open(&target).await;
    run(
        &mut app,
        &[
            "PRAGMA journal_mode = WAL",
            "CREATE TABLE orders (id INTEGER PRIMARY KEY)",
        ],
    )
    .await;
    std::fs::OpenOptions::new()
        .write(true)
        .open(&target)
        .unwrap()
        .set_len(0)
        .unwrap();

    refused_as_in_use(&root, &target).await;

    drop(app);
    let _ = std::fs::remove_dir_all(root);
}

/// Another program writes the files while they are copied.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn files_written_during_their_copy_are_in_use() {
    let root = super::tests::temp_dir("preserved-written");
    let target = root.join("app.db");
    std::fs::write(&target, vec![0xAA; 20_000_000]).unwrap();
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let writer = std::thread::spawn({
        let (wal, stop) = (sidecar(&target, "-wal"), stop.clone());
        move || {
            while !stop.load(std::sync::atomic::Ordering::SeqCst) {
                use std::io::Write as _;
                let mut file = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&wal)
                    .unwrap();
                file.write_all(b"row").unwrap();
            }
        }
    });
    let result = secure(&target, true).await;
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    writer.join().unwrap();
    assert!(matches!(result, Err(SqliteBackupError::DatabaseInUse(_))));
    let names: Vec<_> = files(&root).into_keys().collect();
    assert_eq!(names, ["app.db", "app.db-wal"]);
    let _ = std::fs::remove_dir_all(root);
}

/// What a restore killed while it reserved the database's name leaves.
#[tokio::test]
async fn an_empty_directory_at_the_target_is_explained() {
    let root = super::tests::temp_dir("preserved-empty-directory");
    let (manager, key) = manager_with_snapshot(&root).await;
    let target = root.join("data").join("app.db");
    std::fs::create_dir_all(&target).unwrap();
    let refused = async |options: &SqliteRestoreOptions| {
        manager
            .restore_key(&key, &target, options)
            .await
            .unwrap_err()
            .to_string()
    };
    for options in [force(), SqliteRestoreOptions::new()] {
        let error = refused(&options).await;
        let command = format!("`rmdir {}`", target.display());
        assert!(error.contains(&command), "{error}");
        assert!(target.is_dir());
    }

    // A directory in use for something else is not to be removed.
    std::fs::write(target.join("other"), b"").unwrap();
    for options in [force(), SqliteRestoreOptions::new()] {
        let error = refused(&options).await;
        assert!(!error.contains("rmdir"), "{error}");
    }
    std::fs::remove_file(target.join("other")).unwrap();

    std::fs::remove_dir(&target).unwrap();
    manager
        .restore_key(&key, &target, &SqliteRestoreOptions::new())
        .await
        .unwrap();
    let _ = std::fs::remove_dir_all(root);
}

/// SQLite closes a dropped connection on its own thread.
#[tokio::test]
async fn a_restore_dropped_at_any_point_keeps_the_wal() {
    let root = super::tests::temp_dir("preserved-dropped");
    let target = root.join("app.db");
    damaged(&root, &target, Damage::Header).await;
    let before = std::fs::read(sidecar(&target, "-wal")).unwrap();
    for step in 0..40 {
        let limit = Duration::from_micros(step * 250);
        let _ = tokio::time::timeout(limit, secure(&target, step % 2 == 0)).await;
        tokio::time::sleep(Duration::from_millis(20)).await;
        assert!(
            std::fs::read(sidecar(&target, "-wal")).is_ok_and(|wal| wal == before),
            "dropped after {limit:?}"
        );
    }
    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn the_space_for_the_safety_copy_counts_the_sidecar_files() {
    let root = super::tests::temp_dir("preserved-size");
    let target = root.join("app.db");
    std::fs::write(&target, [0; 100]).unwrap();
    assert_eq!(super::restore::copied_bytes(&target).await.unwrap(), 100);
    std::fs::write(sidecar(&target, "-wal"), [0; 2_000]).unwrap();
    assert_eq!(super::restore::copied_bytes(&target).await.unwrap(), 2_100);
    std::fs::write(sidecar(&target, "-shm"), [0; 30]).unwrap();
    std::fs::write(sidecar(&target, "-journal"), [0; 4]).unwrap();
    assert_eq!(super::restore::copied_bytes(&target).await.unwrap(), 2_134);
    assert!(
        super::restore::copied_bytes(&root.join("missing"))
            .await
            .is_err()
    );
    let _ = std::fs::remove_dir_all(root);
}

/// Here the sidecar files' names are longer than a file name can be.
#[cfg(unix)]
#[tokio::test]
async fn a_sidecar_file_that_cannot_be_measured_is_not_taken_for_a_missing_one() {
    let root = super::tests::temp_dir("preserved-unmeasured");
    let target = root.join("x".repeat(253));
    std::fs::write(&target, [0; 100]).unwrap();
    assert!(super::restore::copied_bytes(&target).await.is_err());
    let _ = std::fs::remove_dir_all(root);
}

/// The `-wal` is a file with a hole, larger than any disk of a test machine.
#[cfg(unix)]
#[tokio::test]
async fn a_wal_without_room_for_its_copy_stops_the_restore_before_it_writes() {
    const WAL: u64 = 8 << 40;
    let root = super::tests::temp_dir("preserved-room");
    let (manager, key) = manager_with_snapshot(&root).await;
    let data = root.join("data");
    std::fs::create_dir_all(&data).unwrap();
    let target = data.join("app.db");
    std::fs::copy(root.join("source.db"), &target).unwrap();
    let wal = std::fs::File::create(sidecar(&target, "-wal")).unwrap();
    wal.set_len(WAL).unwrap();
    drop(wal);

    let result = manager.restore_key(&key, &target, &force()).await;

    assert!(
        matches!(result, Err(SqliteBackupError::InsufficientSpace { needed_bytes, .. }) if needed_bytes > WAL),
        "{result:?}"
    );
    assert_eq!(std::fs::read_dir(&data).unwrap().count(), 2);
    assert_eq!(
        std::fs::metadata(sidecar(&target, "-wal")).unwrap().len(),
        WAL
    );

    // No copy, no room needed for one.
    manager
        .restore_key(&key, &target, &force().with_keep_previous_backup(false))
        .await
        .unwrap();
    let _ = std::fs::remove_dir_all(root);
}
