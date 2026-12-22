//! Uploads a local file to S3 or R2 in parts (SQLite backup snapshots above
//! the single-request limit). Each part is streamed from disk and signed with
//! the SHA-256 computed when the file was hashed, so the provider rejects a
//! part whose bytes changed. Parts are equal in size except the last. An
//! upload that fails is aborted; one whose future is dropped is aborted by a
//! task spawned on the current runtime. Until the provider completes it, an
//! upload in parts is never a readable object.

use super::super::client::{Backend, status};
use super::super::{CloudClient, CloudError};
use super::{MultipartError, codec, protocol};
use crate::storage::StorageError;
use crate::storage::stream::{self, HashedFile, StreamError, StreamPolicy};
use reqwest::{
    Method,
    header::{HeaderMap, HeaderValue},
};
use std::sync::Arc;

fn multipart(error: MultipartError) -> StreamError {
    match error {
        MultipartError::Cloud(error) => error.into(),
        other => StreamError::Storage(StorageError::Driver(format!("upload in parts: {other}"))),
    }
}

/// Sends every part of `file` and completes the upload.
pub(crate) async fn put_in_parts(
    cloud: &Arc<CloudClient>,
    key: &str,
    file: &HashedFile,
    policy: &StreamPolicy,
) -> Result<usize, StreamError> {
    if file.part_sha256.is_empty() {
        return Err(StreamError::Io(
            "the file was not hashed in parts".to_string(),
        ));
    }
    let upload = initiate(cloud, key).await?;
    let mut pending = AbortOnDrop {
        cloud: Some(cloud.clone()),
        key: key.to_string(),
        upload: upload.clone(),
    };
    match send_and_complete(cloud, key, &upload, file, policy).await {
        Ok(largest) => {
            pending.cloud = None;
            Ok(largest)
        }
        Err(error) => {
            if let Some(cloud) = pending.cloud.take() {
                abort(&cloud, key, &upload).await;
            }
            Err(error)
        }
    }
}

async fn initiate(cloud: &CloudClient, key: &str) -> Result<String, StreamError> {
    let marker = uuid::Uuid::new_v4().simple().to_string();
    let mut headers = HeaderMap::new();
    headers.insert(
        "x-amz-meta-rullst-upload",
        HeaderValue::from_str(&marker).map_err(|_| CloudError::Signing)?,
    );
    headers.insert(
        "content-type",
        HeaderValue::from_static("application/octet-stream"),
    );
    let response = cloud
        .multipart_request(
            Method::POST,
            key,
            &[("uploads", String::new())],
            headers,
            &[],
        )
        .await
        .map_err(multipart)?;
    response.expect(200).map_err(multipart)?;
    let doc =
        protocol::parse(&response.body, "InitiateMultipartUploadResult").map_err(multipart)?;
    let root = doc.root_element();
    let invalid = || multipart(MultipartError::InvalidResponse);
    if protocol::field(root, "Bucket").map_err(multipart)? != cloud.bucket
        || protocol::field(root, "Key").map_err(multipart)? != key
    {
        return Err(invalid());
    }
    let upload = protocol::field(root, "UploadId").map_err(multipart)?;
    if !codec::protocol_token(upload, 2048) {
        return Err(invalid());
    }
    Ok(upload.to_string())
}

async fn send_and_complete(
    cloud: &CloudClient,
    key: &str,
    upload: &str,
    file: &HashedFile,
    policy: &StreamPolicy,
) -> Result<usize, StreamError> {
    let mut largest = 0_usize;
    let mut etags = Vec::with_capacity(file.part_sha256.len());
    for (index, sha256) in file.part_sha256.iter().enumerate() {
        let number = index + 1;
        let offset = (index as u64).saturating_mul(file.part_bytes);
        let len = file.part_bytes.min(file.len.saturating_sub(offset));
        let query = [
            ("partNumber", number.to_string()),
            ("uploadId", upload.to_string()),
        ];
        let etag = match &cloud.backend {
            Backend::Mock(_) => {
                let bytes = stream::read_range(&file.path, offset, len, *sha256).await?;
                largest = largest.max(bytes.len());
                let response = cloud
                    .multipart_request(Method::PUT, key, &query, HeaderMap::new(), &bytes)
                    .await
                    .map_err(multipart)?;
                response.expect(200).map_err(multipart)?;
                etag_of(&response.headers)?
            }
            Backend::Live(_) => {
                let response = cloud
                    .put_stream(key, &query, file, offset, len, *sha256, policy.chunk_bytes)
                    .await?;
                status(&response, 200)?;
                largest = largest.max(policy.chunk_bytes);
                etag_of(response.headers())?
            }
        };
        etags.push(etag);
    }

    let mut xml = String::from("<CompleteMultipartUpload>");
    for (index, etag) in etags.iter().enumerate() {
        xml.push_str(&format!(
            "<Part><PartNumber>{}</PartNumber><ETag>{}</ETag></Part>",
            index + 1,
            protocol::escaped(etag)
        ));
    }
    xml.push_str("</CompleteMultipartUpload>");
    let mut headers = HeaderMap::new();
    headers.insert("content-type", HeaderValue::from_static("application/xml"));
    let response = cloud
        .multipart_request(
            Method::POST,
            key,
            &[("uploadId", upload.to_string())],
            headers,
            xml.as_bytes(),
        )
        .await
        .map_err(multipart)?;
    response.expect(200).map_err(multipart)?;
    // S3 can answer 200 with an `<Error>` document when completion fails.
    let doc =
        protocol::parse(&response.body, "CompleteMultipartUploadResult").map_err(multipart)?;
    let root = doc.root_element();
    if protocol::field(root, "Bucket").ok() != Some(&cloud.bucket)
        || protocol::field(root, "Key").ok() != Some(key)
    {
        return Err(multipart(MultipartError::InvalidResponse));
    }
    Ok(largest)
}

fn etag_of(headers: &HeaderMap) -> Result<String, StreamError> {
    let mut values = headers.get_all("etag").iter();
    match (
        values.next().and_then(|value| value.to_str().ok()),
        values.next(),
    ) {
        (Some(etag), None) if protocol::valid_etag(etag) => Ok(etag.to_string()),
        _ => Err(multipart(MultipartError::InvalidResponse)),
    }
}

/// Asks the provider to drop the parts of an unfinished upload. Best effort:
/// a bucket lifecycle rule (`AbortIncompleteMultipartUpload`) removes any
/// that remain.
async fn abort(cloud: &CloudClient, key: &str, upload: &str) {
    let _ = cloud
        .multipart_request(
            Method::DELETE,
            key,
            &[("uploadId", upload.to_string())],
            HeaderMap::new(),
            &[],
        )
        .await;
}

/// Aborts the upload from a spawned task when the future sending it is
/// dropped before it completes or fails.
struct AbortOnDrop {
    cloud: Option<Arc<CloudClient>>,
    key: String,
    upload: String,
}

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        if let Some(cloud) = self.cloud.take()
            && let Ok(runtime) = tokio::runtime::Handle::try_current()
        {
            let key = std::mem::take(&mut self.key);
            let upload = std::mem::take(&mut self.upload);
            runtime.spawn(async move { abort(&cloud, &key, &upload).await });
        }
    }
}
