//! Streamed snapshot transfers against a loopback S3 protocol fixture, a
//! loopback Bunny Storage fixture and the offline mock.

use super::stream::transfer_deadline;
use super::*;
use crate::storage::stream::{StreamError, StreamPolicy, hash_file};
use crate::{Storage, StorageError};
use axum::{
    Router,
    body::Bytes,
    extract::State,
    http::{HeaderMap, Method, StatusCode, Uri},
    routing::any,
};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::net::TcpListener;

fn hex_of(bytes: &[u8]) -> String {
    crate::storage::stream::hex(&Sha256::digest(bytes).into())
}

fn pattern(len: usize) -> Vec<u8> {
    (0..len)
        .map(|i| (i % 253) as u8 ^ (i / 253) as u8)
        .collect()
}

struct TempRoot(PathBuf);

impl TempRoot {
    fn new(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "rullst-cloud-stream-{label}-{}",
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

type Shared<T> = Arc<Mutex<T>>;
/// One request: method, query, `x-amz-content-sha256`, body SHA-256, body length.
type Logged = (String, String, Option<String>, String, usize);

#[derive(Clone, Default)]
struct S3Fixture {
    objects: Shared<BTreeMap<String, Vec<u8>>>,
    /// Upload id -> parts by number.
    uploads: Shared<BTreeMap<String, BTreeMap<u16, Vec<u8>>>>,
    log: Shared<Vec<Logged>>,
    /// A part number answered with HTTP 500.
    fail_part: Shared<Option<u16>>,
    /// A part number answered only after 30 seconds.
    slow_part: Shared<Option<u16>>,
    /// Answers naming another key: on initiation, on completion.
    wrong_initiate_key: Shared<bool>,
    wrong_complete_key: Shared<bool>,
    /// Part ETags without quotes.
    bad_etag: Shared<bool>,
}

fn param<'a>(query: &'a str, name: &str) -> Option<&'a str> {
    query.split('&').find_map(|pair| {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        (key == name).then_some(value)
    })
}

async fn s3_fixture(
    State(state): State<S3Fixture>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> (StatusCode, HeaderMap, Vec<u8>) {
    let query = uri.query().unwrap_or("").to_string();
    let path = uri.path().to_string();
    let claimed = headers
        .get("x-amz-content-sha256")
        .and_then(|value| value.to_str().ok())
        .map(ToString::to_string);
    state.log.lock().unwrap().push((
        method.to_string(),
        query.clone(),
        claimed.clone(),
        hex_of(&body),
        body.len(),
    ));
    let mut out = HeaderMap::new();
    // S3 refuses a body whose SHA-256 differs from the signed one.
    if claimed
        .as_deref()
        .is_some_and(|claim| claim != hex_of(&body))
    {
        return (StatusCode::BAD_REQUEST, out, b"<Error/>".to_vec());
    }
    let (bucket, key) = path
        .trim_start_matches('/')
        .split_once('/')
        .map(|(b, k)| (b.to_string(), k.to_string()))
        .unwrap();
    let resource = format!("<Bucket>{bucket}</Bucket><Key>{key}</Key>");
    let other = format!("<Bucket>{bucket}</Bucket><Key>{key}.other</Key>");
    match (method, param(&query, "uploads"), param(&query, "uploadId")) {
        (Method::POST, Some(_), _) => {
            let id = format!("upload-{}", uuid::Uuid::new_v4().simple());
            state
                .uploads
                .lock()
                .unwrap()
                .insert(id.clone(), BTreeMap::new());
            let named = if *state.wrong_initiate_key.lock().unwrap() {
                &other
            } else {
                &resource
            };
            let xml = format!(
                "<InitiateMultipartUploadResult>{named}<UploadId>{id}</UploadId></InitiateMultipartUploadResult>"
            );
            (StatusCode::OK, out, xml.into_bytes())
        }
        (Method::PUT, _, Some(id)) => {
            let number: u16 = param(&query, "partNumber").unwrap().parse().unwrap();
            if *state.fail_part.lock().unwrap() == Some(number) {
                return (StatusCode::INTERNAL_SERVER_ERROR, out, Vec::new());
            }
            if *state.slow_part.lock().unwrap() == Some(number) {
                tokio::time::sleep(Duration::from_secs(30)).await;
            }
            let mut uploads = state.uploads.lock().unwrap();
            let Some(parts) = uploads.get_mut(id) else {
                return (StatusCode::NOT_FOUND, out, Vec::new());
            };
            parts.insert(number, body.to_vec());
            let etag = if *state.bad_etag.lock().unwrap() {
                hex_of(&body)
            } else {
                format!("\"{}\"", hex_of(&body))
            };
            out.insert("etag", etag.parse().unwrap());
            (StatusCode::OK, out, Vec::new())
        }
        (Method::POST, _, Some(id)) => {
            let Some(parts) = state.uploads.lock().unwrap().remove(id) else {
                return (StatusCode::NOT_FOUND, out, Vec::new());
            };
            let whole: Vec<u8> = parts.into_values().flatten().collect();
            state.objects.lock().unwrap().insert(key, whole);
            let named = if *state.wrong_complete_key.lock().unwrap() {
                &other
            } else {
                &resource
            };
            let xml = format!(
                "<CompleteMultipartUploadResult>{named}<ETag>&quot;done&quot;</ETag></CompleteMultipartUploadResult>"
            );
            (StatusCode::OK, out, xml.into_bytes())
        }
        (Method::DELETE, _, Some(id)) => {
            state.uploads.lock().unwrap().remove(id);
            (StatusCode::NO_CONTENT, out, Vec::new())
        }
        (Method::PUT, None, None) => {
            state.objects.lock().unwrap().insert(key, body.to_vec());
            out.insert("etag", "\"single\"".parse().unwrap());
            (StatusCode::OK, out, Vec::new())
        }
        (Method::GET, None, None) => match state.objects.lock().unwrap().get(&key) {
            Some(bytes) => {
                out.insert(
                    axum::http::header::CONTENT_LENGTH,
                    bytes.len().to_string().parse().unwrap(),
                );
                (StatusCode::OK, out, bytes.clone())
            }
            None => (StatusCode::NOT_FOUND, out, Vec::new()),
        },
        _ => (StatusCode::METHOD_NOT_ALLOWED, out, Vec::new()),
    }
}

async fn serve(state: S3Fixture) -> (String, tokio::task::JoinHandle<()>) {
    let app = Router::new()
        .route("/{*path}", any(s3_fixture))
        .with_state(state);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (format!("http://{addr}"), server)
}

fn live_s3(endpoint: &str) -> Storage {
    Storage::s3("app-backups", "us-east-1")
        .with_cloud_config(
            CloudStorageConfig::new(CloudCredentials::new("AKIDEXAMPLE", "secret").unwrap())
                .with_loopback_test_endpoint(endpoint)
                .unwrap(),
        )
        .unwrap()
}

#[test]
fn streamed_requests_get_one_second_per_mib_beyond_the_deadline() {
    let base = Duration::from_secs(120);
    assert_eq!(transfer_deadline(base, 0), base);
    assert_eq!(transfer_deadline(base, 120 * 1024 * 1024), base);
    assert_eq!(
        transfer_deadline(base, 120 * 1024 * 1024 + 1),
        Duration::from_secs(121)
    );
    assert_eq!(
        transfer_deadline(base, 10 * 1024 * 1024 * 1024),
        Duration::from_secs(10 * 1024)
    );
}

#[tokio::test]
async fn s3_single_put_streams_a_signed_body_and_get_streams_it_back() {
    let root = TempRoot::new("s3-single");
    let state = S3Fixture::default();
    let (endpoint, server) = serve(state.clone()).await;
    let storage = live_s3(&endpoint);
    let bytes = pattern(300 * 1024 + 7);
    let source = root.0.join("snapshot.db");
    std::fs::write(&source, &bytes).unwrap();
    let policy = StreamPolicy {
        chunk_bytes: 4096,
        ..StreamPolicy::default()
    };

    let hashed = hash_file(&source, policy).await.unwrap();
    let held = storage
        .put_file("backups/a.db", &hashed, &policy)
        .await
        .unwrap();
    assert_eq!(held, 4096);
    assert_eq!(
        state.objects.lock().unwrap().get("backups/a.db"),
        Some(&bytes)
    );
    {
        let log = state.log.lock().unwrap();
        let put = log.iter().find(|entry| entry.0 == "PUT").unwrap();
        // Signed with the SHA-256 computed before the upload, which matches.
        assert_eq!(put.2.as_deref(), Some(hex_of(&bytes).as_str()));
        assert_eq!(put.4, bytes.len());
    }

    let dest = root.0.join("download.db");
    let received = storage
        .get_to_file("backups/a.db", &dest, bytes.len() as u64, &policy)
        .await
        .unwrap();
    assert_eq!(received.len, bytes.len() as u64);
    assert_eq!(received.sha256, hashed.sha256);
    assert_eq!(std::fs::read(&dest).unwrap(), bytes);

    // The advertised length above the limit is refused before the body.
    let refused = root.0.join("refused.db");
    assert!(matches!(
        storage
            .get_to_file("backups/a.db", &refused, bytes.len() as u64 - 1, &policy)
            .await,
        Err(StreamError::TooLarge { .. })
    ));
    assert!(!refused.exists());
    assert!(matches!(
        storage
            .get_to_file("backups/missing.db", &refused, u64::MAX, &policy)
            .await,
        Err(StreamError::Storage(StorageError::NotFound(_)))
    ));
    assert!(!refused.exists());
    server.abort();
}

#[tokio::test]
async fn a_file_changed_after_hashing_never_becomes_an_object() {
    let root = TempRoot::new("s3-changed");
    let state = S3Fixture::default();
    let (endpoint, server) = serve(state.clone()).await;
    let storage = live_s3(&endpoint);
    let source = root.0.join("snapshot.db");
    std::fs::write(&source, pattern(64 * 1024)).unwrap();
    let policy = StreamPolicy {
        chunk_bytes: 1024,
        ..StreamPolicy::default()
    };
    let hashed = hash_file(&source, policy).await.unwrap();
    let mut changed = pattern(64 * 1024);
    changed[60_000] ^= 0xff;
    std::fs::write(&source, &changed).unwrap();

    let error = storage
        .put_file("backups/a.db", &hashed, &policy)
        .await
        .unwrap_err();
    assert!(
        matches!(error, StreamError::Io(ref message) if message.contains("changed")),
        "{error:?}"
    );
    assert!(state.objects.lock().unwrap().is_empty());
    server.abort();
}

#[cfg(feature = "storage-multipart")]
#[tokio::test]
async fn s3_upload_in_parts_streams_equal_signed_parts() {
    let root = TempRoot::new("s3-parts");
    let state = S3Fixture::default();
    let (endpoint, server) = serve(state.clone()).await;
    let storage = live_s3(&endpoint);
    let bytes = pattern(10_000);
    let source = root.0.join("snapshot.db");
    std::fs::write(&source, &bytes).unwrap();
    let policy = StreamPolicy {
        chunk_bytes: 512,
        single_put_max: 4_096,
        min_part_bytes: 3_000,
    };
    let hashed = hash_file(&source, policy).await.unwrap();
    assert_eq!(hashed.part_sha256.len(), 4);

    storage
        .put_file("backups/a.db", &hashed, &policy)
        .await
        .unwrap();
    assert_eq!(
        state.objects.lock().unwrap().get("backups/a.db"),
        Some(&bytes)
    );
    let log = state.log.lock().unwrap();
    let parts: Vec<_> = log
        .iter()
        .filter(|entry| entry.0 == "PUT" && entry.1.contains("partNumber"))
        .collect();
    assert_eq!(
        parts.iter().map(|entry| entry.4).collect::<Vec<_>>(),
        [3_000, 3_000, 3_000, 1_000]
    );
    for (part, expected) in parts.iter().zip(bytes.chunks(3_000)) {
        assert_eq!(part.2.as_deref(), Some(hex_of(expected).as_str()));
    }
    assert!(log.iter().all(|entry| entry.0 != "DELETE"));
    drop(log);
    server.abort();
}

#[cfg(feature = "storage-multipart")]
#[tokio::test]
async fn a_failed_part_aborts_the_upload_and_stores_nothing() {
    let root = TempRoot::new("s3-abort");
    let state = S3Fixture::default();
    *state.fail_part.lock().unwrap() = Some(2);
    let (endpoint, server) = serve(state.clone()).await;
    let storage = live_s3(&endpoint);
    let source = root.0.join("snapshot.db");
    std::fs::write(&source, pattern(10_000)).unwrap();
    let policy = StreamPolicy {
        chunk_bytes: 512,
        single_put_max: 4_096,
        min_part_bytes: 3_000,
    };
    let hashed = hash_file(&source, policy).await.unwrap();
    let error = storage
        .put_file("backups/a.db", &hashed, &policy)
        .await
        .unwrap_err();
    assert!(
        matches!(
            error,
            StreamError::Storage(StorageError::Cloud(CloudError::Rejected(500)))
        ),
        "{error:?}"
    );
    assert!(state.objects.lock().unwrap().is_empty());
    assert!(state.uploads.lock().unwrap().is_empty(), "not aborted");
    assert!(
        state
            .log
            .lock()
            .unwrap()
            .iter()
            .any(|entry| entry.0 == "DELETE")
    );
    server.abort();
}

/// Initiation or completion naming another object, and an ETag without its
/// quotes, fail the upload; it is aborted (no upload is left open) except
/// after a completion the provider reports, which is kept as stored.
#[cfg(feature = "storage-multipart")]
#[tokio::test]
async fn provider_answers_for_another_object_or_malformed_fail_the_upload() {
    let root = TempRoot::new("s3-answers");
    let source = root.0.join("snapshot.db");
    std::fs::write(&source, pattern(10_000)).unwrap();
    let policy = StreamPolicy {
        chunk_bytes: 512,
        single_put_max: 4_096,
        min_part_bytes: 3_000,
    };
    let hashed = hash_file(&source, policy).await.unwrap();
    for case in ["initiate", "complete", "etag"] {
        let state = S3Fixture::default();
        match case {
            "initiate" => *state.wrong_initiate_key.lock().unwrap() = true,
            "complete" => *state.wrong_complete_key.lock().unwrap() = true,
            _ => *state.bad_etag.lock().unwrap() = true,
        }
        let (endpoint, server) = serve(state.clone()).await;
        let error = live_s3(&endpoint)
            .put_file("backups/a.db", &hashed, &policy)
            .await
            .unwrap_err();
        assert!(
            matches!(error, StreamError::Storage(StorageError::Driver(_))),
            "{case}: {error:?}"
        );
        if case != "initiate" {
            assert!(
                state
                    .log
                    .lock()
                    .unwrap()
                    .iter()
                    .any(|entry| entry.0 == "DELETE"),
                "{case}: not aborted"
            );
        }
        if case == "etag" {
            assert!(state.objects.lock().unwrap().is_empty());
            assert!(state.uploads.lock().unwrap().is_empty());
        }
        server.abort();
    }
}

/// Dropping an upload in parts while a part is being sent aborts it from a
/// spawned task.
#[cfg(feature = "storage-multipart")]
#[tokio::test]
async fn a_dropped_upload_in_parts_is_aborted() {
    let root = TempRoot::new("s3-dropped");
    let state = S3Fixture::default();
    *state.slow_part.lock().unwrap() = Some(2);
    let (endpoint, server) = serve(state.clone()).await;
    let storage = live_s3(&endpoint);
    let source = root.0.join("snapshot.db");
    std::fs::write(&source, pattern(10_000)).unwrap();
    let policy = StreamPolicy {
        chunk_bytes: 512,
        single_put_max: 4_096,
        min_part_bytes: 3_000,
    };
    let hashed = hash_file(&source, policy).await.unwrap();
    let task =
        tokio::spawn(async move { storage.put_file("backups/a.db", &hashed, &policy).await });
    for _ in 0..1_000 {
        if state
            .log
            .lock()
            .unwrap()
            .iter()
            .any(|entry| entry.1.contains("partNumber=2"))
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    task.abort();
    let _ = task.await;
    for _ in 0..1_000 {
        if state.uploads.lock().unwrap().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert!(state.uploads.lock().unwrap().is_empty(), "not aborted");
    assert!(state.objects.lock().unwrap().is_empty());
    server.abort();
}

#[derive(Clone, Default)]
struct BunnyFixture {
    objects: Shared<BTreeMap<String, Vec<u8>>>,
    lengths: Shared<Vec<Option<String>>>,
}

async fn bunny_fixture(
    State(state): State<BunnyFixture>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> (StatusCode, HeaderMap, Vec<u8>) {
    let mut out = HeaderMap::new();
    if headers.get("accesskey").and_then(|v| v.to_str().ok()) != Some("bunny-zone-key") {
        return (StatusCode::UNAUTHORIZED, out, Vec::new());
    }
    let path = uri.path().to_string();
    match method {
        Method::PUT => {
            state.lengths.lock().unwrap().push(
                headers
                    .get(axum::http::header::CONTENT_LENGTH)
                    .and_then(|v| v.to_str().ok())
                    .map(ToString::to_string),
            );
            state.objects.lock().unwrap().insert(path, body.to_vec());
            (StatusCode::CREATED, out, Vec::new())
        }
        Method::GET => match state.objects.lock().unwrap().get(&path) {
            Some(bytes) => {
                out.insert(
                    axum::http::header::CONTENT_LENGTH,
                    bytes.len().to_string().parse().unwrap(),
                );
                (StatusCode::OK, out, bytes.clone())
            }
            None => (StatusCode::NOT_FOUND, out, Vec::new()),
        },
        _ => (StatusCode::METHOD_NOT_ALLOWED, out, Vec::new()),
    }
}

/// Bunny Storage takes the snapshot in one streamed `PUT`, above the
/// single-request size S3 and R2 split at, and answers `201 Created`.
#[tokio::test]
async fn bunny_streams_one_put_of_any_size_and_streams_it_back() {
    let root = TempRoot::new("bunny");
    let state = BunnyFixture::default();
    let app = Router::new()
        .route("/{*path}", any(bunny_fixture))
        .with_state(state.clone());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    let storage = Storage::bunny_storage("zone")
        .with_cloud_config(
            CloudStorageConfig::new(CloudCredentials::access_key("bunny-zone-key").unwrap())
                .with_loopback_test_endpoint(format!("http://{addr}"))
                .unwrap(),
        )
        .unwrap();
    let bytes = pattern(50_000);
    let source = root.0.join("snapshot.db");
    std::fs::write(&source, &bytes).unwrap();
    let policy = StreamPolicy {
        chunk_bytes: 1024,
        single_put_max: 4_096,
        min_part_bytes: 3_000,
    };
    let hashed = hash_file(&source, policy).await.unwrap();
    storage
        .put_file("backups/a.db", &hashed, &policy)
        .await
        .unwrap();
    assert_eq!(
        state.objects.lock().unwrap().get("/zone/backups/a.db"),
        Some(&bytes)
    );
    assert_eq!(*state.lengths.lock().unwrap(), [Some("50000".to_string())]);
    let dest = root.0.join("download.db");
    let received = storage
        .get_to_file("backups/a.db", &dest, 50_000, &policy)
        .await
        .unwrap();
    assert_eq!(received.sha256, hashed.sha256);
    assert_eq!(std::fs::read(&dest).unwrap(), bytes);
    server.abort();
}

#[test]
fn an_object_above_one_request_needs_uploads_in_parts_on_s3() {
    let storage = live_s3("http://127.0.0.1:9");
    let policy = StreamPolicy {
        single_put_max: 100,
        ..StreamPolicy::default()
    };
    assert!(storage.check_upload_size(100, &policy).is_ok());
    let above = storage.check_upload_size(101, &policy);
    if cfg!(feature = "storage-multipart") {
        assert!(above.is_ok());
    } else {
        assert!(
            matches!(above, Err(StorageError::Unsupported(ref m)) if m.contains("storage-multipart"))
        );
    }
    // Bunny Storage takes any size in one request.
    let bunny = Storage::bunny_storage("zone")
        .with_cloud_config(CloudStorageConfig::new(
            CloudCredentials::access_key("mock_bunny").unwrap(),
        ))
        .unwrap();
    assert!(bunny.check_upload_size(u64::MAX, &policy).is_ok());
}

#[tokio::test]
async fn the_offline_mock_round_trips_in_one_request_and_in_parts() {
    let root = TempRoot::new("mock");
    let storage = Storage::s3("app-backups", "us-east-1")
        .with_cloud_config(CloudStorageConfig::new(
            CloudCredentials::new("mock_access", "mock_secret").unwrap(),
        ))
        .unwrap();
    let bytes = pattern(10_000);
    let source = root.0.join("snapshot.db");
    std::fs::write(&source, &bytes).unwrap();
    // One request, also at the single-request size exactly.
    let mut policies = vec![
        StreamPolicy {
            chunk_bytes: 512,
            ..StreamPolicy::default()
        },
        StreamPolicy {
            chunk_bytes: 512,
            single_put_max: 10_000,
            min_part_bytes: 3_000,
        },
    ];
    if cfg!(feature = "storage-multipart") {
        policies.push(StreamPolicy {
            chunk_bytes: 512,
            single_put_max: 4_096,
            min_part_bytes: 3_000,
        });
    }
    for (index, policy) in policies.into_iter().enumerate() {
        let key = format!("backups/{index}.db");
        let hashed = hash_file(&source, policy).await.unwrap();
        storage.put_file(&key, &hashed, &policy).await.unwrap();
        assert_eq!(storage.get(&key).await.unwrap(), bytes);
        let dest = root.0.join(format!("download-{index}.db"));
        let received = storage
            .get_to_file(&key, &dest, u64::MAX, &policy)
            .await
            .unwrap();
        assert_eq!(received.sha256, hashed.sha256);
        assert!(received.largest_buffer <= 512);
        assert_eq!(std::fs::read(&dest).unwrap(), bytes);
        assert!(matches!(
            storage
                .get_to_file(&key, &root.0.join("small.db"), 9_999, &policy)
                .await,
            Err(StreamError::TooLarge {
                at_least: 10_000,
                max: 9_999
            })
        ));
    }

    // A file changed after it was hashed is not stored in the mock either.
    let policy = StreamPolicy {
        chunk_bytes: 512,
        single_put_max: 4_096,
        min_part_bytes: 3_000,
    };
    let mut changed_policies = vec![StreamPolicy::default()];
    if cfg!(feature = "storage-multipart") {
        changed_policies.push(policy);
    }
    for (index, policy) in changed_policies.into_iter().enumerate() {
        std::fs::write(&source, &bytes).unwrap();
        let hashed = hash_file(&source, policy).await.unwrap();
        let mut changed = bytes.clone();
        changed[9_000] ^= 1;
        std::fs::write(&source, &changed).unwrap();
        let key = format!("backups/changed-{index}.db");
        assert!(matches!(
            storage.put_file(&key, &hashed, &policy).await,
            Err(StreamError::Io(_))
        ));
        assert!(matches!(
            storage.get(&key).await,
            Err(StorageError::NotFound(_))
        ));
        std::fs::write(&source, &bytes[..9_999]).unwrap();
        assert!(storage.put_file(&key, &hashed, &policy).await.is_err());
    }
}
