use super::*;
use crate::storage::Storage;
use std::time::Duration;

/// A unique directory under the system temporary directory, removed on drop.
struct TempRoot(PathBuf);

impl TempRoot {
    fn new(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "rullst-stream-{label}-{}",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `len` bytes that differ from offset to offset.
fn pattern(len: usize) -> Vec<u8> {
    (0..len)
        .map(|i| (i % 251) as u8 ^ (i / 251) as u8)
        .collect()
}

fn small(chunk: usize) -> StreamPolicy {
    StreamPolicy {
        chunk_bytes: chunk,
        ..StreamPolicy::default()
    }
}

fn names_in(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn part_size_keeps_at_most_ten_thousand_equal_parts() {
    let policy = StreamPolicy::default();
    assert_eq!(policy.part_bytes(1), MIN_PART_BYTES);
    assert_eq!(
        policy.part_bytes(MIN_PART_BYTES * MAX_PARTS),
        MIN_PART_BYTES
    );
    // One byte more needs larger parts, rounded up to whole MiB.
    let larger = policy.part_bytes(MIN_PART_BYTES * MAX_PARTS + 1);
    assert_eq!(larger, MIN_PART_BYTES + 1024 * 1024);
    let five_tib = 5 * 1024 * 1024 * 1024 * 1024_u64;
    let part = policy.part_bytes(five_tib);
    assert!(five_tib.div_ceil(part) <= MAX_PARTS);
    assert_eq!(part % (1024 * 1024), 0);
    // A small minimum is kept as it is while 10,000 parts suffice.
    let small_parts = StreamPolicy {
        min_part_bytes: 3_000,
        ..policy
    };
    assert_eq!(small_parts.part_bytes(30_000_000), 3_000);
    assert_eq!(small_parts.part_bytes(30_000_001), 1024 * 1024);
    // Never a zero-byte part.
    assert_eq!(
        StreamPolicy {
            min_part_bytes: 0,
            ..policy
        }
        .part_bytes(0),
        1
    );
}

#[test]
fn an_object_goes_in_one_request_up_to_the_five_gibibytes_s3_takes() {
    let policy = StreamPolicy::default();
    assert!(policy.one_request(0));
    assert!(policy.one_request(5_368_709_120));
    assert!(!policy.one_request(5_368_709_121));
}

#[tokio::test]
async fn hashing_a_large_file_holds_sixty_four_kibibytes() {
    let root = TempRoot::new("default-chunk");
    let path = root.0.join("data.bin");
    let bytes = pattern(200_000);
    std::fs::write(&path, &bytes).unwrap();
    let hashed = hash_file(&path, StreamPolicy::default()).await.unwrap();
    assert_eq!(hashed.sha256, <[u8; 32]>::from(Sha256::digest(&bytes)));
    assert_eq!(hashed.largest_buffer, 65_536);
}

#[tokio::test]
async fn hashing_holds_one_chunk_and_hashes_each_part() {
    let root = TempRoot::new("hash");
    let path = root.0.join("data.bin");
    let bytes = pattern(10_000);
    std::fs::write(&path, &bytes).unwrap();

    let whole = hash_file(&path, small(512)).await.unwrap();
    assert_eq!(whole.len, 10_000);
    assert_eq!(whole.sha256, <[u8; 32]>::from(Sha256::digest(&bytes)));
    assert_eq!(whole.head, bytes[..16]);
    assert_eq!(whole.largest_buffer, 512);
    assert_eq!(whole.part_bytes, 0);
    assert!(whole.part_sha256.is_empty());

    // Above the single-request size, parts of 3000 bytes (the last 1000).
    let parts = StreamPolicy {
        chunk_bytes: 700,
        single_put_max: 9_999,
        min_part_bytes: 3_000,
    };
    let hashed = hash_file(&path, parts).await.unwrap();
    assert_eq!(hashed.sha256, whole.sha256);
    assert_eq!(hashed.part_bytes, 3_000);
    let expected: Vec<[u8; 32]> = bytes
        .chunks(3_000)
        .map(|part| Sha256::digest(part).into())
        .collect();
    assert_eq!(hashed.part_sha256, expected);
    assert_eq!(hashed.largest_buffer, 700);

    // At the single-request size exactly, no parts; an exact multiple of the
    // part size has no short last part.
    let at_limit = hash_file(
        &path,
        StreamPolicy {
            single_put_max: 10_000,
            ..parts
        },
    )
    .await
    .unwrap();
    assert_eq!(at_limit.part_bytes, 0);
    assert!(at_limit.part_sha256.is_empty());
    let exact = hash_file(
        &path,
        StreamPolicy {
            min_part_bytes: 5_000,
            ..parts
        },
    )
    .await
    .unwrap();
    assert_eq!(exact.part_sha256.len(), 2);
    assert_eq!(
        exact.part_sha256[1],
        <[u8; 32]>::from(Sha256::digest(&bytes[5_000..]))
    );
}

#[tokio::test]
async fn local_round_trip_holds_one_chunk_whatever_the_size() {
    let root = TempRoot::new("local");
    let source = root.0.join("source.bin");
    let bytes = pattern(1024 * 1024 + 17);
    std::fs::write(&source, &bytes).unwrap();
    let storage = Storage::local(root.0.join("store").to_string_lossy());
    let policy = small(1024);

    let hashed = hash_file(&source, policy).await.unwrap();
    let held = storage
        .put_file("backups/a.db", &hashed, &policy)
        .await
        .unwrap();
    assert_eq!(held, 1024);
    assert_eq!(storage.get("backups/a.db").await.unwrap(), bytes);
    assert!(
        names_in(&root.0.join("store/backups"))
            .iter()
            .all(|name| !name.starts_with(".rullst-put-"))
    );

    let dest = root.0.join("download.bin");
    let received = storage
        .get_to_file("backups/a.db", &dest, u64::MAX, &policy)
        .await
        .unwrap();
    assert_eq!(received.len, bytes.len() as u64);
    assert_eq!(received.sha256, hashed.sha256);
    assert_eq!(received.head, bytes[..16]);
    assert!(received.largest_buffer <= 1024);
    assert_eq!(std::fs::read(&dest).unwrap(), bytes);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&dest).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}

#[tokio::test]
async fn a_file_changed_after_hashing_is_never_stored() {
    let root = TempRoot::new("changed");
    let source = root.0.join("source.bin");
    std::fs::write(&source, pattern(4096)).unwrap();
    let storage = Storage::local(root.0.join("store").to_string_lossy());
    let policy = small(512);
    let hashed = hash_file(&source, policy).await.unwrap();

    // Same length, one byte different.
    let mut changed = pattern(4096);
    changed[4000] ^= 1;
    std::fs::write(&source, &changed).unwrap();
    let error = storage
        .put_file("b/x.db", &hashed, &policy)
        .await
        .unwrap_err();
    assert!(matches!(error, StreamError::Io(ref message) if message.contains("changed")));
    // Longer than it was.
    std::fs::write(&source, pattern(5000)).unwrap();
    assert!(matches!(
        storage.put_file("b/x.db", &hashed, &policy).await,
        Err(StreamError::Io(_))
    ));
    assert!(names_in(&root.0.join("store/b")).is_empty());
}

#[tokio::test]
async fn a_download_over_the_limit_leaves_no_file() {
    let root = TempRoot::new("limit");
    let storage = Storage::local(root.0.join("store").to_string_lossy());
    storage.put("b/x.db", &pattern(2048)).await.unwrap();
    let dest = root.0.join("download.bin");
    assert!(matches!(
        storage
            .get_to_file("b/x.db", &dest, 2047, &small(256))
            .await,
        Err(StreamError::TooLarge {
            at_least: 2048,
            max: 2047
        })
    ));
    assert!(!dest.exists());
    assert!(
        storage
            .get_to_file("b/x.db", &dest, 2048, &small(256))
            .await
            .is_ok()
    );
    // An existing destination is never overwritten.
    assert!(matches!(
        storage
            .get_to_file("b/x.db", &dest, 4096, &small(256))
            .await,
        Err(StreamError::Io(_))
    ));
    assert_eq!(std::fs::read(&dest).unwrap(), pattern(2048));
}

#[test]
fn a_destination_file_is_removed_unless_finished() {
    let root = TempRoot::new("dest");
    let path = root.0.join("partial.bin");
    let mut file = DestFile::create(&path, 10).unwrap();
    file.write(b"0123456789").unwrap();
    assert!(path.exists());
    drop(file);
    assert!(!path.exists(), "an unfinished download must not remain");

    let mut file = DestFile::create(&path, 10).unwrap();
    file.write(b"01234").unwrap();
    assert!(matches!(
        file.write(b"567890"),
        Err(StreamError::TooLarge {
            at_least: 11,
            max: 10
        })
    ));
    drop(file);
    assert!(!path.exists());

    let mut file = DestFile::create(&path, 10).unwrap();
    file.write(b"0123").unwrap();
    file.write(b"456").unwrap();
    let received = file.finish().unwrap();
    assert_eq!(received.len, 7);
    assert_eq!(received.largest_buffer, 4);
    assert_eq!(std::fs::read(&path).unwrap(), b"0123456");
}

/// A blocking job that reports its start, then polls `cancel` until it is set.
fn spin_until_cancelled(
    cancel: &std::sync::atomic::AtomicBool,
    started: &std::sync::mpsc::Sender<()>,
    stopped: &std::sync::mpsc::Sender<bool>,
) -> Result<(), StreamError> {
    started.send(()).unwrap();
    let outcome = loop {
        if let Err(error) = check_cancel(cancel) {
            break error;
        }
        std::thread::sleep(Duration::from_millis(1));
    };
    stopped
        .send(matches!(outcome, StreamError::Cancelled))
        .unwrap();
    Ok(())
}

/// Dropping the future of a blocking job sets the flag it polls, so it stops
/// at its next check instead of running to the end.
#[tokio::test]
async fn dropping_the_future_stops_the_blocking_job() {
    let (started_tx, started_rx) = std::sync::mpsc::channel();
    let (stopped_tx, stopped_rx) = std::sync::mpsc::channel();
    let job = blocking(move |cancel| spin_until_cancelled(cancel, &started_tx, &stopped_tx));
    let handle = tokio::spawn(job);
    tokio::task::spawn_blocking(move || started_rx.recv().unwrap())
        .await
        .unwrap();
    handle.abort();
    let cancelled = tokio::task::spawn_blocking(move || {
        stopped_rx.recv_timeout(Duration::from_secs(10)).unwrap()
    })
    .await
    .unwrap();
    assert!(cancelled);
}

/// A download cancelled at any point leaves no destination file once its
/// blocking job has stopped.
#[test]
fn a_cancelled_download_leaves_no_file() {
    // With one blocking thread, a job queued after the cancelled download
    // runs once that download's own job has ended.
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .max_blocking_threads(1)
        .build()
        .unwrap()
        .block_on(cancel_downloads());
}

async fn cancel_downloads() {
    let root = TempRoot::new("cancel");
    let storage = Storage::local(root.0.join("store").to_string_lossy());
    storage.put("b/x.db", &pattern(512 * 1024)).await.unwrap();
    for (attempt, micros) in [0_u64, 50, 200, 1_000, 5_000].into_iter().enumerate() {
        let dest = root.0.join(format!("download-{attempt}.bin"));
        let finished = tokio::time::timeout(
            Duration::from_micros(micros),
            storage.get_to_file("b/x.db", &dest, u64::MAX, &small(64)),
        )
        .await;
        if finished.is_ok() {
            // Completed before the deadline: the file is whole.
            assert_eq!(std::fs::read(&dest).unwrap(), pattern(512 * 1024));
            continue;
        }
        tokio::task::spawn_blocking(|| ()).await.unwrap();
        assert!(!dest.exists(), "attempt {attempt} left {}", dest.display());
    }
}

#[test]
fn free_space_is_reported_and_enforced() {
    let root = TempRoot::new("space");
    assert!(space::ensure_room(&root.0, 0).is_ok());
    #[cfg(any(unix, windows))]
    {
        let available = space::available_bytes(&root.0).unwrap();
        assert!(available > 1024 * 1024, "{available}");
        assert!(matches!(
            space::ensure_room(&root.0, u64::MAX),
            Err(StreamError::InsufficientSpace { needed: u64::MAX, available: reported, .. })
                if reported > 0
        ));
    }
    // A path that cannot be examined does not block the transfer.
    assert!(space::ensure_room(&root.0.join("missing/dir"), u64::MAX).is_ok());
}

#[test]
fn exactly_the_space_needed_is_enough() {
    let dir = Path::new("/backups");
    assert!(space::check_room(dir, 100, Some(100)).is_ok());
    assert!(matches!(
        space::check_room(dir, 101, Some(100)),
        Err(StreamError::InsufficientSpace {
            needed: 101,
            available: 100,
            ..
        })
    ));
    assert!(space::check_room(dir, u64::MAX, None).is_ok());
}

/// Small reads still record exactly the first 16 bytes, which the magic
/// check of a snapshot reads.
#[tokio::test]
async fn the_head_is_the_first_sixteen_bytes_whatever_the_chunk() {
    let root = TempRoot::new("head");
    let bytes = pattern(100);
    let path = root.0.join("source.db");
    std::fs::write(&path, &bytes).unwrap();
    let policy = StreamPolicy {
        chunk_bytes: 5,
        ..StreamPolicy::default()
    };
    let hashed = hash_file(&path, policy).await.unwrap();
    assert_eq!(hashed.head, bytes[..HEAD_BYTES]);

    let dest = root.0.join("dest.db");
    let mut file = DestFile::create(&dest, 1_000).unwrap();
    for piece in bytes.chunks(5) {
        file.write(piece).unwrap();
    }
    assert_eq!(file.finish().unwrap().head, bytes[..HEAD_BYTES]);
}
