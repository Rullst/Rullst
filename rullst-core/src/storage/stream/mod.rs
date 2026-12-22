//! Streaming transfers between a local file and storage, used by SQLite
//! backups: bounded buffers, SHA-256 computed as the bytes pass, and the file
//! work done off the async runtime threads.
//!
//! A blocking job (hashing, copying, writing) checks a cancellation flag
//! between chunks. When the future that started it is dropped, the job stops
//! at its next chunk and removes the file it was writing, so a cancelled
//! transfer leaves neither a destination object nor a partly written file.

use super::{LocalDriver, Storage, StorageDriver, StorageError};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

mod file;
pub(crate) mod space;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests;

pub(crate) use file::DestFile;

/// Size of each read and write buffer (64 KiB).
pub(crate) const DEFAULT_CHUNK_BYTES: usize = 64 * 1024;
/// Largest object one S3 or R2 `PUT` uploads (5 GiB); a larger one is
/// uploaded in parts.
pub(crate) const SINGLE_PUT_MAX_BYTES: u64 = 5 * 1024 * 1024 * 1024;
/// Smallest part of an upload in parts (64 MiB, above the 5 MiB S3 minimum).
pub(crate) const MIN_PART_BYTES: u64 = 64 * 1024 * 1024;
/// Most parts S3 and R2 accept in one upload.
pub(crate) const MAX_PARTS: u64 = 10_000;
/// Leading bytes kept from a transfer (the SQLite header magic is 16).
const HEAD_BYTES: usize = 16;

/// Buffer and request sizes of a streaming transfer. Tests lower them to
/// prove that the buffers, not the file, bound the memory used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct StreamPolicy {
    pub(crate) chunk_bytes: usize,
    pub(crate) single_put_max: u64,
    pub(crate) min_part_bytes: u64,
}

impl Default for StreamPolicy {
    fn default() -> Self {
        Self {
            chunk_bytes: DEFAULT_CHUNK_BYTES,
            single_put_max: SINGLE_PUT_MAX_BYTES,
            min_part_bytes: MIN_PART_BYTES,
        }
    }
}

impl StreamPolicy {
    /// Whether an object of `len` bytes goes to S3 or R2 in one `PUT`.
    pub(crate) fn one_request(&self, len: u64) -> bool {
        len <= self.single_put_max
    }

    /// Size of every part but the last when `len` bytes go in parts: the
    /// minimum part size, or more (whole MiB) so there are at most 10,000.
    pub(crate) fn part_bytes(&self, len: u64) -> u64 {
        let needed = len.div_ceil(MAX_PARTS);
        if needed <= self.min_part_bytes {
            self.min_part_bytes.max(1)
        } else {
            needed.div_ceil(1024 * 1024).saturating_mul(1024 * 1024)
        }
    }
}

/// Why a streaming transfer failed.
#[derive(Debug)]
pub(crate) enum StreamError {
    /// The storage backend failed.
    Storage(StorageError),
    /// The object or file is larger than the transfer allows.
    TooLarge { at_least: u64, max: u64 },
    /// The filesystem holding `path` has less room than the transfer needs.
    InsufficientSpace {
        path: PathBuf,
        needed: u64,
        available: u64,
    },
    /// A local file could not be read, written or synced, or changed while
    /// it was transferred.
    Io(String),
    /// The future that started the job was dropped.
    Cancelled,
}

impl From<StorageError> for StreamError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

#[cfg(feature = "storage-s3")]
impl From<super::cloud::CloudError> for StreamError {
    fn from(error: super::cloud::CloudError) -> Self {
        Self::Storage(StorageError::from(error))
    }
}

pub(crate) fn io_error(context: &str) -> impl Fn(std::io::Error) -> StreamError + '_ {
    move |error| StreamError::Io(format!("{context}: {error}"))
}

/// Sets its flag when dropped, which stops the blocking job sharing it.
struct CancelOnDrop(Arc<AtomicBool>);

impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}

/// Fails with [`StreamError::Cancelled`] once `cancel` is set.
pub(crate) fn check_cancel(cancel: &AtomicBool) -> Result<(), StreamError> {
    if cancel.load(Ordering::Acquire) {
        Err(StreamError::Cancelled)
    } else {
        Ok(())
    }
}

/// Runs `job` on the blocking thread pool. Dropping the returned future sets
/// the flag `job` receives, so it stops at its next check.
pub(crate) async fn blocking<T: Send + 'static>(
    job: impl FnOnce(&AtomicBool) -> Result<T, StreamError> + Send + 'static,
) -> Result<T, StreamError> {
    let flag = Arc::new(AtomicBool::new(false));
    let _cancel_on_drop = CancelOnDrop(flag.clone());
    tokio::task::spawn_blocking(move || job(&flag))
        .await
        .map_err(|error| StreamError::Io(format!("blocking task failed: {error}")))?
}

/// A local file read once to be hashed: its length, SHA-256 and first bytes
/// and, for an upload in parts, the SHA-256 of each part.
#[derive(Clone, Debug)]
pub(crate) struct HashedFile {
    pub(crate) path: PathBuf,
    pub(crate) len: u64,
    pub(crate) sha256: [u8; 32],
    pub(crate) head: Vec<u8>,
    /// Size of every part but the last; 0 when the file goes in one request.
    /// Read by uploads in parts (`storage-multipart`).
    #[cfg_attr(not(feature = "storage-multipart"), allow(dead_code))]
    pub(crate) part_bytes: u64,
    #[cfg_attr(not(feature = "storage-multipart"), allow(dead_code))]
    pub(crate) part_sha256: Vec<[u8; 32]>,
    /// Largest buffer the hashing held.
    pub(crate) largest_buffer: usize,
}

/// What a download wrote to its destination file.
#[derive(Clone, Debug)]
pub(crate) struct Received {
    pub(crate) len: u64,
    pub(crate) sha256: [u8; 32],
    pub(crate) head: Vec<u8>,
    /// Largest buffer the download held.
    pub(crate) largest_buffer: usize,
}

/// Lowercase hexadecimal form of a SHA-256 digest.
pub(crate) fn hex(digest: &[u8; 32]) -> String {
    let mut out = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn digest(hasher: Sha256) -> [u8; 32] {
    hasher.finalize().into()
}

/// Reads `path` once with one `chunk_bytes` buffer, off the runtime threads.
pub(crate) async fn hash_file(
    path: &Path,
    policy: StreamPolicy,
) -> Result<HashedFile, StreamError> {
    let path = path.to_path_buf();
    blocking(move |cancel| hash_file_blocking(&path, policy, cancel)).await
}

fn hash_file_blocking(
    path: &Path,
    policy: StreamPolicy,
    cancel: &AtomicBool,
) -> Result<HashedFile, StreamError> {
    let mut file = std::fs::File::open(path).map_err(io_error("open the file to hash"))?;
    let len = file
        .metadata()
        .map_err(io_error("read the file's size"))?
        .len();
    let part_bytes = if policy.one_request(len) {
        0
    } else {
        policy.part_bytes(len)
    };
    let mut whole = Sha256::new();
    let mut part = Sha256::new();
    let mut part_filled = 0_u64;
    let mut part_sha256 = Vec::new();
    let mut head = Vec::with_capacity(HEAD_BYTES);
    let mut buffer = vec![0_u8; policy.chunk_bytes.max(1)];
    let mut total = 0_u64;
    loop {
        check_cancel(cancel)?;
        let read = file
            .read(&mut buffer)
            .map_err(io_error("read the file to hash"))?;
        if read == 0 {
            break;
        }
        let mut bytes = buffer.get(..read).unwrap_or_default();
        total += read as u64;
        whole.update(bytes);
        let take = HEAD_BYTES.saturating_sub(head.len()).min(bytes.len());
        head.extend_from_slice(bytes.get(..take).unwrap_or_default());
        while part_bytes > 0 && !bytes.is_empty() {
            let room = usize::try_from(part_bytes - part_filled).unwrap_or(usize::MAX);
            let (now, rest) = bytes.split_at(room.min(bytes.len()));
            part.update(now);
            part_filled += now.len() as u64;
            if part_filled == part_bytes {
                part_sha256.push(digest(std::mem::take(&mut part)));
                part_filled = 0;
            }
            bytes = rest;
        }
    }
    if total != len {
        return Err(StreamError::Io(
            "the file changed size while it was hashed".to_string(),
        ));
    }
    if part_filled > 0 {
        part_sha256.push(digest(part));
    }
    Ok(HashedFile {
        path: path.to_path_buf(),
        len,
        sha256: digest(whole),
        head,
        part_bytes,
        part_sha256,
        largest_buffer: buffer.len(),
    })
}

impl Storage {
    /// Refuses, before anything is read, an upload this destination cannot
    /// take in one request and could not take in parts in this build.
    // Only a build without `storage-multipart` refuses anything here, and
    // `an_object_above_one_request_needs_uploads_in_parts_on_s3` covers that
    // build; the mutation campaign builds every feature, where this is
    // always `Ok(())`.
    #[cfg_attr(mutants, mutants::skip)]
    pub(crate) fn check_upload_size(
        &self,
        len: u64,
        policy: &StreamPolicy,
    ) -> Result<(), StorageError> {
        #[cfg(feature = "storage-s3")]
        if let Some(cloud) = &self.cloud {
            return cloud.check_upload_size(len, policy);
        }
        let _ = (len, policy);
        Ok(())
    }

    /// Uploads `file` to `key` from disk, verifying on the way that it still
    /// has the length and SHA-256 it was hashed with. Returns the largest
    /// buffer the upload held.
    pub(crate) async fn put_file(
        &self,
        key: &str,
        file: &HashedFile,
        policy: &StreamPolicy,
    ) -> Result<usize, StreamError> {
        #[cfg(feature = "storage-s3")]
        if let Some(cloud) = &self.cloud {
            return super::cloud::put_file(cloud, key, file, policy).await;
        }
        match &self.driver {
            StorageDriver::Local { base_path } => {
                LocalDriver::new(base_path)
                    .put_file(key, file, policy)
                    .await
            }
            _ => Err(StorageError::Unsupported(
                "uploads to this backend require a configured cloud client".to_string(),
            )
            .into()),
        }
    }

    /// Downloads `key` into a new file at `dest` (created owner-only on
    /// Unix), at most `max` bytes, synced before it returns. On failure or
    /// cancellation `dest` is removed.
    pub(crate) async fn get_to_file(
        &self,
        key: &str,
        dest: &Path,
        max: u64,
        policy: &StreamPolicy,
    ) -> Result<Received, StreamError> {
        #[cfg(feature = "storage-s3")]
        if let Some(cloud) = &self.cloud {
            return cloud.get_to_file(key, dest, max, policy).await;
        }
        match &self.driver {
            StorageDriver::Local { base_path } => {
                LocalDriver::new(base_path)
                    .get_to_file(key, dest, max, policy)
                    .await
            }
            _ => Err(StorageError::Unsupported(
                "downloads from this backend require a configured cloud client".to_string(),
            )
            .into()),
        }
    }
}

impl LocalDriver {
    async fn put_file(
        &self,
        key: &str,
        file: &HashedFile,
        policy: &StreamPolicy,
    ) -> Result<usize, StreamError> {
        let target = self.resolve_write_path(key).await?;
        let parent = target
            .parent()
            .ok_or_else(|| StorageError::PathTraversal("storage path has no parent".to_string()))?
            .to_path_buf();
        space::ensure_room(&parent, file.len)?;
        let (file, chunk) = (file.clone(), policy.chunk_bytes.max(1));
        blocking(move |cancel| copy_and_replace(&file, &target, &parent, chunk, cancel)).await
    }

    async fn get_to_file(
        &self,
        key: &str,
        dest: &Path,
        max: u64,
        policy: &StreamPolicy,
    ) -> Result<Received, StreamError> {
        let source = self.resolve_existing_path(key).await?;
        let len = tokio::fs::metadata(&source)
            .await
            .map_err(StorageError::from)?
            .len();
        if len > max {
            return Err(StreamError::TooLarge { at_least: len, max });
        }
        let (dest, chunk) = (dest.to_path_buf(), policy.chunk_bytes.max(1));
        blocking(move |cancel| copy_to_dest(cancel, &source, &dest, max, chunk)).await
    }
}

/// Copies `source` into a new `dest` in `chunk`-byte reads, on a blocking
/// thread, stopping at the next chunk once `cancel` is set.
fn copy_to_dest(
    cancel: &AtomicBool,
    source: &Path,
    dest: &Path,
    max: u64,
    chunk: usize,
) -> Result<Received, StreamError> {
    check_cancel(cancel)?;
    let mut input = std::fs::File::open(source).map_err(io_error("open the stored object"))?;
    let mut output = DestFile::create(dest, max)?;
    let mut buffer = vec![0_u8; chunk];
    loop {
        check_cancel(cancel)?;
        let read = input
            .read(&mut buffer)
            .map_err(io_error("read the stored object"))?;
        if read == 0 {
            break;
        }
        output.write(buffer.get(..read).unwrap_or_default())?;
    }
    check_cancel(cancel)?;
    output.finish()
}

/// Copies `file` to a new temporary file beside `target`, checks that the
/// copy has the hashed length and SHA-256, syncs it and renames it over
/// `target`. The temporary file is removed on failure or cancellation.
fn copy_and_replace(
    file: &HashedFile,
    target: &Path,
    parent: &Path,
    chunk: usize,
    cancel: &AtomicBool,
) -> Result<usize, StreamError> {
    let temporary = parent.join(format!(
        "{}{}.tmp",
        super::local_write::TEMPORARY_PREFIX,
        uuid::Uuid::new_v4().simple()
    ));
    let result = copy_then_rename(file, &temporary, target, chunk, cancel);
    if result.is_err() {
        // The rename did not happen, so this is never the object.
        let _ = std::fs::remove_file(&temporary);
    }
    result.map(|()| chunk)
}

fn copy_then_rename(
    file: &HashedFile,
    temporary: &Path,
    target: &Path,
    chunk: usize,
    cancel: &AtomicBool,
) -> Result<(), StreamError> {
    let mut input = std::fs::File::open(&file.path).map_err(io_error("open the file to upload"))?;
    // `create_new` never follows or reuses an existing entry, a symlink included.
    let mut output = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(temporary)
        .map_err(io_error("create the temporary object"))?;
    let mut hasher = Sha256::new();
    let mut copied = 0_u64;
    let mut buffer = vec![0_u8; chunk];
    loop {
        check_cancel(cancel)?;
        let read = input
            .read(&mut buffer)
            .map_err(io_error("read the file to upload"))?;
        if read == 0 {
            break;
        }
        let bytes = buffer.get(..read).unwrap_or_default();
        copied += read as u64;
        if copied > file.len {
            break;
        }
        hasher.update(bytes);
        output
            .write_all(bytes)
            .map_err(io_error("write the temporary object"))?;
    }
    if copied != file.len || digest(hasher) != file.sha256 {
        return Err(StreamError::Io(
            "the file changed after it was hashed; nothing was stored".to_string(),
        ));
    }
    output
        .sync_all()
        .map_err(io_error("sync the temporary object"))?;
    drop(output);
    check_cancel(cancel)?;
    // Atomic on POSIX; `std` replaces an existing destination on Windows.
    std::fs::rename(temporary, target).map_err(io_error("rename the object into place"))
}

/// Reads `len` bytes of `path` from `offset` into memory, checking their
/// SHA-256: the offline cloud mock, which keeps objects in memory, takes
/// them whole.
#[cfg(feature = "storage-s3")]
pub(crate) async fn read_range(
    path: &Path,
    offset: u64,
    len: u64,
    expected: [u8; 32],
) -> Result<Vec<u8>, StreamError> {
    use std::io::{Seek, SeekFrom};

    let path = path.to_path_buf();
    blocking(move |cancel| {
        check_cancel(cancel)?;
        let mut file = std::fs::File::open(&path).map_err(io_error("open the file to upload"))?;
        file.seek(SeekFrom::Start(offset))
            .map_err(io_error("seek in the file to upload"))?;
        let mut bytes = Vec::new();
        file.take(len)
            .read_to_end(&mut bytes)
            .map_err(io_error("read the file to upload"))?;
        if bytes.len() as u64 != len || Sha256::digest(&bytes).as_slice() != expected {
            return Err(StreamError::Io(
                "the file changed after it was hashed; nothing was stored".to_string(),
            ));
        }
        Ok(bytes)
    })
    .await
}
