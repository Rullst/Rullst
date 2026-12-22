//! Streamed transfers to S3 and Bunny Storage loopback fixtures: provider
//! answers that fail an upload in parts, a dropped upload, Bunny's single
//! request, transport failures and the request body's contract.

use super::stream::FileBody;
#[cfg(feature = "storage-multipart")]
use super::stream_tests::{S3Fixture, serve};
use super::stream_tests::{Shared, TempRoot, live_s3, pattern};
use super::*;
use crate::Storage;
use crate::StorageError;
use crate::storage::stream::{StreamError, StreamPolicy, hash_file};
use axum::{
    Router,
    body::Bytes,
    extract::State,
    http::{HeaderMap, Method, StatusCode, Uri},
    routing::any,
};
use http_body::Body as _;
use sha2::Digest;
#[cfg(feature = "storage-multipart")]
use std::time::Duration;
use std::{
    collections::BTreeMap,
    pin::Pin,
    sync::{Arc, atomic::AtomicBool},
};
use tokio::net::TcpListener;

/// Initiation or completion naming another object, and an ETag without its
/// quotes, fail the upload; once an upload was initiated, it is aborted.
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

/// A request that fails in transport is a storage error, not a file that
/// changed after it was hashed.
#[tokio::test]
async fn a_transport_failure_is_reported_as_a_storage_error() {
    let root = TempRoot::new("transport");
    // A port nothing listens on: bind one, then close it.
    let closed = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = closed.local_addr().unwrap();
    drop(closed);
    let storage = live_s3(&format!("http://{addr}"));
    let source = root.0.join("snapshot.db");
    std::fs::write(&source, pattern(4_000)).unwrap();
    let policy = StreamPolicy::default();
    let hashed = hash_file(&source, policy).await.unwrap();
    let error = storage
        .put_file("backups/a.db", &hashed, &policy)
        .await
        .unwrap_err();
    assert!(matches!(error, StreamError::Storage(_)), "{error:?}");
}

/// The request body reports its exact length and its end, and checks the
/// digest before it yields the last chunk.
#[tokio::test]
async fn the_request_body_reports_its_length_and_end() {
    let root = TempRoot::new("body");
    let bytes = pattern(2_500);
    let source = root.0.join("snapshot.db");
    std::fs::write(&source, &bytes).unwrap();
    let expected: [u8; 32] = sha2::Sha256::digest(&bytes[500..]).into();
    let changed = Arc::new(AtomicBool::new(false));
    let mut body = FileBody::open(&source, 500, 2_000, expected, 1_024, changed.clone())
        .await
        .unwrap();
    assert_eq!(body.size_hint().exact(), Some(2_000));
    assert!(!body.is_end_stream());
    let mut sent = Vec::new();
    while let Some(frame) = std::future::poll_fn(|cx| Pin::new(&mut body).poll_frame(cx)).await {
        sent.extend_from_slice(frame.unwrap().data_ref().unwrap());
        assert_eq!(body.size_hint().exact(), Some(2_000 - sent.len() as u64));
    }
    assert!(body.is_end_stream());
    assert_eq!(sent, bytes[500..]);
    assert!(!changed.load(std::sync::atomic::Ordering::Acquire));
}

/// The offline mock takes an object of exactly its 64 MiB capacity and refuses
/// a larger one before reading the file (the digest below is wrong, which a
/// read would report). The files are sparse: no disk blocks are written.
#[tokio::test]
async fn the_mock_refuses_an_object_above_its_capacity_before_reading_it() {
    let root = TempRoot::new("mock-capacity");
    let storage = Storage::s3("app-backups", "us-east-1")
        .with_cloud_config(CloudStorageConfig::new(
            CloudCredentials::new("mock_access", "mock_secret").unwrap(),
        ))
        .unwrap();
    let capacity = super::mock::MAX_BYTES as u64;
    let policy = StreamPolicy::default();

    let above = root.0.join("above.db");
    std::fs::File::create(&above)
        .unwrap()
        .set_len(capacity + 1)
        .unwrap();
    let unread = crate::storage::stream::HashedFile {
        path: above,
        len: capacity + 1,
        sha256: [0; 32],
        head: Vec::new(),
        part_bytes: 0,
        part_sha256: Vec::new(),
        largest_buffer: 0,
    };
    assert!(matches!(
        storage.put_file("backups/above.db", &unread, &policy).await,
        Err(StreamError::Storage(StorageError::Cloud(
            CloudError::MockUnavailable
        )))
    ));

    let exact = root.0.join("exact.db");
    std::fs::File::create(&exact)
        .unwrap()
        .set_len(capacity)
        .unwrap();
    let hashed = hash_file(&exact, policy).await.unwrap();
    storage
        .put_file("backups/exact.db", &hashed, &policy)
        .await
        .unwrap();
    assert_eq!(
        storage
            .metadata("backups/exact.db")
            .await
            .unwrap()
            .size_bytes,
        capacity
    );
}
