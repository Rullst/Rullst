#![cfg(all(feature = "s3", feature = "sqlite"))]
//! An S3 create whose sidecar `PUT` failed is sent again after its lease,
//! because the S3 adapter declares its create idempotent (13.1). Loopback
//! protocol fixture only; no S3, R2 or MinIO service.
use axum::{
    Router,
    body::Bytes,
    extract::State,
    http::{Method, StatusCode, Uri},
    response::{IntoResponse, Response},
};
use rullst_media::{s3::*, sqlite::*, *};
use std::{
    collections::BTreeMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicI64, Ordering},
    },
};

const NOW: i64 = 1_800_000_000;

#[derive(Default)]
struct Bucket {
    objects: BTreeMap<String, Vec<u8>>,
    /// `PUT` requests received, answered or not.
    puts: usize,
    /// The next `PUT` requests to answer with `503 Service Unavailable`.
    failing_puts: usize,
    /// The next `PUT` requests to store and then answer with `503`.
    lost_puts: usize,
}
type Shared = Arc<Mutex<Bucket>>;

async fn object(State(bucket): State<Shared>, method: Method, uri: Uri, body: Bytes) -> Response {
    let mut bucket = bucket.lock().unwrap();
    let key = uri.path().to_owned();
    match method {
        Method::PUT => {
            bucket.puts += 1;
            if bucket.failing_puts > 0 {
                bucket.failing_puts -= 1;
                return StatusCode::SERVICE_UNAVAILABLE.into_response();
            }
            bucket.objects.insert(key, body.to_vec());
            if bucket.lost_puts > 0 {
                bucket.lost_puts -= 1;
                return StatusCode::SERVICE_UNAVAILABLE.into_response();
            }
            StatusCode::OK.into_response()
        }
        Method::GET | Method::HEAD => match bucket.objects.get(&key) {
            Some(bytes) => (
                [
                    ("content-type", "application/json".to_owned()),
                    ("content-length", bytes.len().to_string()),
                ],
                if method == Method::GET {
                    bytes.clone()
                } else {
                    Vec::new()
                },
            )
                .into_response(),
            None => StatusCode::NOT_FOUND.into_response(),
        },
        Method::DELETE => {
            bucket.objects.remove(&key);
            StatusCode::NO_CONTENT.into_response()
        }
        _ => StatusCode::METHOD_NOT_ALLOWED.into_response(),
    }
}

async fn fixture() -> (S3Storage, Shared) {
    let bucket = Shared::default();
    let app = Router::new().fallback(object).with_state(bucket.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await });
    let config = S3Config::custom(
        LibraryId::new(5).unwrap(),
        format!("http://{address}"),
        "us-east-1",
        "videos",
        S3Credentials::new("fixture_access", "fixture_secret").unwrap(),
    )
    .unwrap()
    .with_key_prefix("course/")
    .unwrap();
    (S3Storage::for_protocol_tests(config).unwrap(), bucket)
}

#[derive(Clone)]
struct TestClock(Arc<AtomicI64>);
impl Clock for TestClock {
    fn now(&self) -> Result<i64, MediaError> {
        Ok(self.0.load(Ordering::SeqCst))
    }
}

struct Teacher;
impl Authorization for Teacher {
    async fn check(
        &self,
        actor: &Reference,
        _scope: &Scope,
        _action: Action,
    ) -> Result<Permission, MediaError> {
        if actor.as_str() != "teacher" {
            return Err(MediaError::Denied);
        }
        Permission::until(NOW + 10_000)
    }
}

async fn service(
    dir: &tempfile::TempDir,
) -> (MediaService<S3Storage, TestClock>, Shared, Arc<AtomicI64>) {
    let (provider, bucket) = fixture().await;
    let now = Arc::new(AtomicI64::new(NOW));
    let store = SqliteMedia::initialize(
        dir.path().join("video.sqlite"),
        StoreConfig::testing(provider.binding(), 16).unwrap(),
        TestClock(now.clone()),
    )
    .await
    .unwrap();
    (MediaService::new(provider, store).unwrap(), bucket, now)
}

#[test]
fn only_the_s3_adapter_declares_an_idempotent_create() {
    assert!(
        S3Storage::new(
            S3Config::r2(
                LibraryId::new(3).unwrap(),
                "0123abcd",
                "videos",
                S3Credentials::new("mock_access", "mock_secret").unwrap(),
            )
            .unwrap()
        )
        .unwrap()
        .create_is_idempotent()
    );
}

#[tokio::test]
async fn a_create_whose_sidecar_put_failed_is_sent_again_after_its_lease() {
    let dir = tempfile::tempdir().unwrap();
    let (app, bucket, now) = service(&dir).await;
    let (teacher, scope, id) = (
        Reference::new("teacher").unwrap(),
        Scope::new("school-a", "rust-course").unwrap(),
        Reference::new("lesson-1").unwrap(),
    );
    let metadata = Metadata::new("Ownership", "Transcript.").unwrap();
    bucket.lock().unwrap().failing_puts = 1;
    assert_eq!(
        app.create(&Teacher, &teacher, &scope, &id, metadata.clone())
            .await
            .unwrap_err(),
        MediaError::Unavailable
    );
    let pending = app.get(&Teacher, &teacher, &scope, &id).await.unwrap();
    assert_eq!(pending.lifecycle, Lifecycle::Creating);
    assert!(pending.pending);
    assert_eq!(pending.failure, None);
    // Within its lease the create is still in flight.
    now.fetch_add(44, Ordering::SeqCst);
    assert_eq!(
        app.reconcile(&Teacher, &teacher, &scope, &id)
            .await
            .unwrap_err(),
        MediaError::Busy
    );
    assert_eq!(bucket.lock().unwrap().puts, 1);
    // A second transient failure leaves it pending, not stopped.
    now.fetch_add(2, Ordering::SeqCst);
    bucket.lock().unwrap().failing_puts = 1;
    assert_eq!(
        app.reconcile(&Teacher, &teacher, &scope, &id)
            .await
            .unwrap_err(),
        MediaError::Unavailable
    );
    let pending = app.get(&Teacher, &teacher, &scope, &id).await.unwrap();
    assert!(pending.pending);
    assert_eq!(pending.failure, None);
    assert_eq!(bucket.lock().unwrap().puts, 2);
    now.fetch_add(46, Ordering::SeqCst);
    let created = app
        .reconcile(&Teacher, &teacher, &scope, &id)
        .await
        .unwrap();
    assert_eq!(created.lifecycle, Lifecycle::Active);
    assert!(!created.pending);
    assert_eq!(created.failure, None);
    assert_eq!(created.metadata.title(), "Ownership");
    let video = created.video.unwrap();
    // The resent create, then the metadata update.
    assert_eq!(bucket.lock().unwrap().puts, 4);
    let remote = app.provider().get(&video).await.unwrap().unwrap();
    assert_eq!(remote.title, "Ownership");
    app.close().await;
}

#[tokio::test]
async fn a_sidecar_that_landed_is_bound_without_another_put() {
    let dir = tempfile::tempdir().unwrap();
    let (app, bucket, now) = service(&dir).await;
    let (teacher, scope, id) = (
        Reference::new("teacher").unwrap(),
        Scope::new("school-a", "rust-course").unwrap(),
        Reference::new("lesson-1").unwrap(),
    );
    let metadata = Metadata::new("Ownership", "Transcript.").unwrap();
    // The sidecar is stored, but its answer is lost.
    bucket.lock().unwrap().lost_puts = 1;
    assert_eq!(
        app.create(&Teacher, &teacher, &scope, &id, metadata)
            .await
            .unwrap_err(),
        MediaError::Unavailable
    );
    now.fetch_add(46, Ordering::SeqCst);
    let created = app
        .reconcile(&Teacher, &teacher, &scope, &id)
        .await
        .unwrap();
    assert_eq!(created.lifecycle, Lifecycle::Active);
    assert_eq!(created.metadata.title(), "Ownership");
    // The lost create and the metadata update; the found sidecar is not
    // written again.
    assert_eq!(bucket.lock().unwrap().puts, 2);
    app.close().await;
}
