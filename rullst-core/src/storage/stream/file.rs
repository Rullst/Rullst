//! A new file a download writes, hashing what it receives.

use super::{HEAD_BYTES, Received, StreamError, digest, io_error};
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Path, PathBuf};

/// A file created for one download (owner-only on Unix), removed when
/// dropped unless [`DestFile::finish`] synced it.
pub(crate) struct DestFile {
    file: Option<std::fs::File>,
    path: PathBuf,
    hasher: Sha256,
    len: u64,
    max: u64,
    head: Vec<u8>,
    largest_buffer: usize,
}

impl DestFile {
    /// Creates `path`, which must not exist.
    pub(crate) fn create(path: &Path, max: u64) -> Result<Self, StreamError> {
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let file = options
            .open(path)
            .map_err(io_error("create the download file"))?;
        Ok(Self {
            file: Some(file),
            path: path.to_path_buf(),
            hasher: Sha256::new(),
            len: 0,
            max,
            head: Vec::with_capacity(HEAD_BYTES),
            largest_buffer: 0,
        })
    }

    /// Appends `bytes`, failing once more than `max` bytes arrived.
    pub(crate) fn write(&mut self, bytes: &[u8]) -> Result<(), StreamError> {
        self.len = self.len.saturating_add(bytes.len() as u64);
        if self.len > self.max {
            return Err(StreamError::TooLarge {
                at_least: self.len,
                max: self.max,
            });
        }
        self.largest_buffer = self.largest_buffer.max(bytes.len());
        if self.head.len() < HEAD_BYTES {
            let take = (HEAD_BYTES - self.head.len()).min(bytes.len());
            self.head
                .extend_from_slice(bytes.get(..take).unwrap_or_default());
        }
        self.hasher.update(bytes);
        self.file
            .as_mut()
            .ok_or(StreamError::Cancelled)?
            .write_all(bytes)
            .map_err(io_error("write the download file"))
    }

    /// Syncs the file and keeps it.
    pub(crate) fn finish(mut self) -> Result<Received, StreamError> {
        let file = self.file.take().ok_or(StreamError::Cancelled)?;
        if let Err(error) = file.sync_all() {
            drop(file);
            let _ = std::fs::remove_file(&self.path);
            return Err(StreamError::Io(format!("sync the download file: {error}")));
        }
        Ok(Received {
            len: self.len,
            sha256: digest(std::mem::take(&mut self.hasher)),
            head: std::mem::take(&mut self.head),
            largest_buffer: self.largest_buffer,
        })
    }
}

impl Drop for DestFile {
    fn drop(&mut self) {
        // Closed first: Windows does not remove an open file.
        if let Some(file) = self.file.take() {
            drop(file);
            let _ = std::fs::remove_file(&self.path);
        }
    }
}
