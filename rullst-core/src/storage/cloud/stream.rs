//! Streamed uploads and downloads of large objects (SQLite backup
//! snapshots): request bodies are read from disk one buffer at a time and
//! responses are written to disk as they arrive, so memory stays bounded
//! whatever the object's size. The offline mock keeps objects in memory and
//! takes them whole, within its own 64 MiB capacity.

use super::client::{
    AuthMode, Backend, bunny_headers, content_length, status, status_any, transport,
};
use super::{CloudClient, CloudError, signing};
use crate::storage::StorageError;
use crate::storage::stream::{
    self, DestFile, HashedFile, Received, StreamError, StreamPolicy, check_cancel, hex, io_error,
};
use axum::body::Bytes;
use http_body::{Frame, SizeHint};
use reqwest::{
    Method,
    header::{self, HeaderValue},
};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll};
use std::time::{Duration, SystemTime};
use tokio::io::{AsyncRead, AsyncSeekExt, ReadBuf};

/// Chunks a download may queue for its writer thread.
const SINK_QUEUE: usize = 4;

/// Deadline of one streamed request moving `bytes`: the configured deadline,
/// or one second per MiB when that is longer, so a transfer at 1 MiB/s
/// (8 Mbit/s) still completes.
pub(super) fn transfer_deadline(timeout: Duration, bytes: u64) -> Duration {
    timeout.max(Duration::from_secs(bytes.div_ceil(1024 * 1024)))
}

/// Uploads `file` to `key`: in one streamed `PUT`, or in parts on S3 and R2
/// above `policy.single_put_max`. Returns the largest buffer it held.
pub(crate) async fn put_file(
    cloud: &Arc<CloudClient>,
    key: &str,
    file: &HashedFile,
    policy: &StreamPolicy,
) -> Result<usize, StreamError> {
    signing::validate_key(key)?;
    cloud.check_upload_size(file.len, policy)?;
    if !cloud.is_bunny() && file.len > policy.single_put_max {
        return put_in_parts(cloud, key, file, policy).await;
    }
    if let Backend::Mock(store) = &cloud.backend {
        if !fits_mock(file.len) {
            return Err(CloudError::MockUnavailable.into());
        }
        let bytes = stream::read_range(&file.path, 0, file.len, file.sha256).await?;
        store.put(key, &bytes)?;
        return Ok(bytes.len());
    }
    let response = cloud
        .put_stream(key, &[], file, 0, file.len, file.sha256, policy.chunk_bytes)
        .await?;
    match cloud.auth {
        AuthMode::SigV4 => status(&response, 200)?,
        AuthMode::BunnyAccessKey => status_any(&response, &[200, 201])?,
    }
    Ok(policy.chunk_bytes)
}

/// Whether the offline mock could hold an object of `len` bytes, checked
/// before the file is read into memory.
// The boundary would need a 64 MiB file; the mock enforces its capacity again.
#[cfg_attr(mutants, mutants::skip)]
fn fits_mock(len: u64) -> bool {
    len <= super::mock::MAX_BYTES as u64
}

#[cfg(feature = "storage-multipart")]
async fn put_in_parts(
    cloud: &Arc<CloudClient>,
    key: &str,
    file: &HashedFile,
    policy: &StreamPolicy,
) -> Result<usize, StreamError> {
    super::multipart::upload_file::put_in_parts(cloud, key, file, policy).await
}

/// Refused earlier by `check_upload_size`; kept for the types.
#[cfg(not(feature = "storage-multipart"))]
#[cfg_attr(mutants, mutants::skip)]
async fn put_in_parts(
    cloud: &Arc<CloudClient>,
    _key: &str,
    file: &HashedFile,
    policy: &StreamPolicy,
) -> Result<usize, StreamError> {
    Err(cloud.check_upload_size(file.len, policy).err().map_or_else(
        || StreamError::Io("uploads in parts are not built".to_string()),
        StreamError::Storage,
    ))
}

impl CloudClient {
    /// An object above `policy.single_put_max` goes to S3 or R2 in parts,
    /// which this build supports (`storage-multipart`).
    #[cfg(feature = "storage-multipart")]
    #[cfg_attr(mutants, mutants::skip)] // nothing to refuse
    pub(crate) fn check_upload_size(
        &self,
        _len: u64,
        _policy: &StreamPolicy,
    ) -> Result<(), StorageError> {
        Ok(())
    }

    /// An object above `policy.single_put_max` goes to S3 or R2 in parts,
    /// which needs the `storage-multipart` feature. Bunny Storage takes any
    /// size in one request.
    #[cfg(not(feature = "storage-multipart"))]
    // Compiled only without `storage-multipart`, where
    // `an_object_above_one_request_needs_uploads_in_parts_on_s3` covers it;
    // the mutation campaign builds every feature, so it never compiles this.
    #[cfg_attr(mutants, mutants::skip)]
    pub(crate) fn check_upload_size(
        &self,
        len: u64,
        policy: &StreamPolicy,
    ) -> Result<(), StorageError> {
        if self.is_bunny() || len <= policy.single_put_max {
            return Ok(());
        }
        Err(StorageError::Unsupported(format!(
            "an object larger than {} bytes is uploaded to S3 or R2 in parts, which needs the `storage-multipart` feature",
            policy.single_put_max
        )))
    }

    /// One `PUT` of `len` bytes of `file` from `offset`, streamed from disk
    /// and signed with their known SHA-256 (`sha256`); `query` selects a part.
    #[allow(clippy::too_many_arguments)]
    pub(super) async fn put_stream(
        &self,
        key: &str,
        query: &[(&str, String)],
        file: &HashedFile,
        offset: u64,
        len: u64,
        sha256: [u8; 32],
        chunk: usize,
    ) -> Result<reqwest::Response, StreamError> {
        let Backend::Live(client) = &self.backend else {
            return Err(CloudError::MockUnavailable.into());
        };
        let mut url = signing::object_url(&self.endpoint, &self.bucket, key)?;
        if !query.is_empty() {
            url.query_pairs_mut()
                .extend_pairs(query.iter().map(|(name, value)| (*name, value.as_str())));
        }
        let mut headers = match self.auth {
            AuthMode::SigV4 => signing::headers_for_streamed_put(
                &self.config,
                &self.region,
                &url,
                hex(&sha256),
                SystemTime::now(),
            )?,
            AuthMode::BunnyAccessKey => bunny_headers(
                self.config.credentials.credentials.secret_access_key(),
                &Method::PUT,
            )?,
        };
        headers.insert(header::CONTENT_LENGTH, HeaderValue::from(len));
        let changed = Arc::new(AtomicBool::new(false));
        let body = FileBody::open(&file.path, offset, len, sha256, chunk, changed.clone()).await?;
        let deadline = transfer_deadline(self.config.timeout, len);
        let request = client
            .request(Method::PUT, url)
            .headers(headers)
            .body(reqwest::Body::wrap(body))
            .timeout(deadline);
        let sent = tokio::time::timeout(deadline, request.send())
            .await
            .map_err(|_| CloudError::Timeout)?;
        match sent {
            Ok(response) => Ok(response),
            Err(_) if changed.load(Ordering::Acquire) => Err(StreamError::Io(
                "the file changed after it was hashed; nothing was stored".to_string(),
            )),
            Err(error) => Err(transport(error).into()),
        }
    }

    /// Downloads `key` into the new file `dest`, at most `max` bytes, through
    /// a writer thread fed a few chunks at a time.
    pub(crate) async fn get_to_file(
        &self,
        key: &str,
        dest: &Path,
        max: u64,
        policy: &StreamPolicy,
    ) -> Result<Received, StreamError> {
        signing::validate_key(key)?;
        let dest = dest.to_path_buf();
        let client = match &self.backend {
            Backend::Live(client) => client,
            Backend::Mock(store) => {
                let size = store.metadata(key)?.size_bytes;
                if size > max {
                    return Err(StreamError::TooLarge {
                        at_least: size,
                        max,
                    });
                }
                let bytes = store.get(key, usize::MAX)?;
                let chunk = policy.chunk_bytes.max(1);
                return stream::blocking(move |cancel| {
                    let mut output = DestFile::create(&dest, max)?;
                    for piece in bytes.chunks(chunk) {
                        check_cancel(cancel)?;
                        output.write(piece)?;
                    }
                    output.finish()
                })
                .await;
            }
        };
        let url = signing::object_url(&self.endpoint, &self.bucket, key)?;
        let headers = match self.auth {
            AuthMode::SigV4 => signing::headers(
                &self.config,
                &self.region,
                &Method::GET,
                &url,
                &[],
                SystemTime::now(),
            )?,
            AuthMode::BunnyAccessKey => bunny_headers(
                self.config.credentials.credentials.secret_access_key(),
                &Method::GET,
            )?,
        };
        let request = client
            .request(Method::GET, url)
            .headers(headers)
            .timeout(transfer_deadline(self.config.timeout, max));
        let mut response = tokio::time::timeout(self.config.timeout, request.send())
            .await
            .map_err(|_| CloudError::Timeout)?
            .map_err(transport)?;
        status(&response, 200)?;
        let expected = content_length(&response)?;
        if let Some(len) = expected
            && len > max
        {
            return Err(StreamError::TooLarge { at_least: len, max });
        }
        let deadline = transfer_deadline(self.config.timeout, expected.unwrap_or(max));

        let (sender, mut receiver) = tokio::sync::mpsc::channel::<Option<Bytes>>(SINK_QUEUE);
        let writer_dest = dest.clone();
        let writer = stream::blocking(move |cancel| {
            let mut output = DestFile::create(&writer_dest, max)?;
            loop {
                check_cancel(cancel)?;
                match receiver.blocking_recv() {
                    Some(Some(chunk)) => output.write(&chunk)?,
                    Some(None) => return output.finish(),
                    // The download stopped; the file is removed with `output`.
                    None => return Err(StreamError::Cancelled),
                }
            }
        });
        let fetch = async move {
            let outcome = tokio::time::timeout(deadline, async {
                while let Some(chunk) = response.chunk().await.map_err(transport)? {
                    if sender.send(Some(chunk)).await.is_err() {
                        // The writer stopped; its own error is reported.
                        return Ok(false);
                    }
                }
                Ok::<bool, CloudError>(true)
            })
            .await
            .map_err(|_| CloudError::Timeout)?;
            if outcome? {
                let _ = sender.send(None).await;
            }
            Ok::<(), CloudError>(())
        };
        let (fetched, written) = tokio::join!(fetch, writer);
        fetched?;
        let received = written?;
        if expected.is_some_and(|len| len != received.len) {
            let _ = tokio::fs::remove_file(&dest).await;
            return Err(CloudError::InvalidResponse.into());
        }
        Ok(received)
    }
}

/// The request body of a streamed `PUT`: `remaining` bytes of a file read
/// one buffer at a time. The SHA-256 of what was read is checked before the
/// last chunk is sent; if it differs (the file changed after it was hashed)
/// the body fails instead, so the server never receives a complete body.
pub(super) struct FileBody {
    file: tokio::fs::File,
    remaining: u64,
    buffer: Vec<u8>,
    hasher: Option<Sha256>,
    expected: [u8; 32],
    changed: Arc<AtomicBool>,
}

impl FileBody {
    pub(super) async fn open(
        path: &Path,
        offset: u64,
        len: u64,
        expected: [u8; 32],
        chunk: usize,
        changed: Arc<AtomicBool>,
    ) -> Result<Self, StreamError> {
        let mut file = tokio::fs::File::open(path)
            .await
            .map_err(io_error("open the file to upload"))?;
        file.seek(std::io::SeekFrom::Start(offset))
            .await
            .map_err(io_error("seek in the file to upload"))?;
        Ok(Self {
            file,
            remaining: len,
            buffer: vec![0_u8; chunk.max(1)],
            hasher: Some(Sha256::new()),
            expected,
            changed,
        })
    }

    fn changed(&self, message: &'static str) -> std::io::Error {
        self.changed.store(true, Ordering::Release);
        std::io::Error::other(message)
    }
}

impl http_body::Body for FileBody {
    type Data = Bytes;
    type Error = std::io::Error;

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Self::Data>, Self::Error>>> {
        let this = self.get_mut();
        if this.remaining == 0 {
            return Poll::Ready(None);
        }
        let want = usize::try_from(this.remaining)
            .unwrap_or(usize::MAX)
            .min(this.buffer.len());
        let Some(window) = this.buffer.get_mut(..want) else {
            return Poll::Ready(Some(Err(std::io::Error::other("upload buffer"))));
        };
        let mut read = ReadBuf::new(window);
        match Pin::new(&mut this.file).poll_read(cx, &mut read) {
            Poll::Pending => Poll::Pending,
            Poll::Ready(Err(error)) => Poll::Ready(Some(Err(error))),
            Poll::Ready(Ok(())) => {
                let filled = read.filled();
                if filled.is_empty() {
                    return Poll::Ready(Some(Err(this.changed("the file to upload ended early"))));
                }
                this.remaining -= filled.len() as u64;
                if let Some(hasher) = this.hasher.as_mut() {
                    hasher.update(filled);
                }
                let chunk = Bytes::copy_from_slice(filled);
                if this.remaining == 0 {
                    let digest: Option<[u8; 32]> =
                        this.hasher.take().map(|hasher| hasher.finalize().into());
                    if digest != Some(this.expected) {
                        return Poll::Ready(Some(Err(
                            this.changed("the file changed after it was hashed")
                        )));
                    }
                }
                Poll::Ready(Some(Ok(Frame::data(chunk))))
            }
        }
    }

    fn is_end_stream(&self) -> bool {
        self.remaining == 0
    }

    fn size_hint(&self) -> SizeHint {
        SizeHint::with_exact(self.remaining)
    }
}
