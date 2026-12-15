use super::*;
use crate::{Storage, StorageError};
use axum::{
    Router,
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::any,
};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::net::TcpListener;

#[test]
fn bunny_configuration_validates_zone_region_and_credentials() {
    let bad_access_keys = [
        "bad secret".to_string(),
        "bad\nsecret".to_string(),
        "k".repeat(257),
    ];
    for key in bad_access_keys {
        assert_eq!(
            CloudCredentials::access_key(key).unwrap_err(),
            CloudError::Configuration
        );
    }
    assert!(CloudCredentials::access_key("k".repeat(256)).is_ok());

    let mock = CloudCredentials::access_key("mock_bunny_key").unwrap();
    assert_eq!(
        CloudStorageConfig::new(mock)
            .require_production()
            .unwrap_err(),
        CloudError::Configuration
    );

    let live = CloudCredentials::access_key("bunny-zone-write-password-123").unwrap();
    for bad_zone in [
        "",
        "-zone",
        "zone-",
        "_zone",
        "zone_",
        "BAD",
        "bad.zone",
        "bad/zone",
        &"a".repeat(65),
    ] {
        assert_eq!(
            Storage::bunny_storage(bad_zone)
                .with_cloud_config(CloudStorageConfig::new(live.clone()))
                .unwrap_err(),
            StorageError::Cloud(CloudError::Configuration),
            "zone={bad_zone}"
        );
    }
    assert!(
        Storage::bunny_storage("a".repeat(64))
            .with_cloud_config(CloudStorageConfig::new(live.clone()))
            .is_ok()
    );
    for bad_region in ["d", "DE", "de1", "toolongregion"] {
        assert_eq!(
            Storage::bunny_storage_in("app-backups", bad_region)
                .with_cloud_config(CloudStorageConfig::new(live.clone()))
                .unwrap_err(),
            StorageError::Cloud(CloudError::Configuration),
            "region={bad_region}"
        );
    }

    let ok_default = Storage::bunny_storage("app_backups-1")
        .with_cloud_config(
            CloudStorageConfig::new(live.clone())
                .require_production()
                .unwrap(),
        )
        .unwrap();
    assert!(!ok_default.is_cloud_mock());
    let ok_ny = Storage::bunny_storage_in("app-backups", "ny")
        .with_cloud_config(CloudStorageConfig::new(live).require_production().unwrap())
        .unwrap();
    assert!(!ok_ny.is_cloud_mock());
}

#[test]
fn bunny_rejects_session_tokens_signed_urls_and_multipart() {
    let s3_creds = CloudCredentials::new("ACCESSKEY", "SECRETKEY")
        .unwrap()
        .with_session_token("temp-token", SystemTime::now() + Duration::from_secs(3600))
        .unwrap();
    assert_eq!(
        Storage::bunny_storage("app-backups")
            .with_cloud_config(CloudStorageConfig::new(s3_creds))
            .unwrap_err(),
        StorageError::Cloud(CloudError::Configuration)
    );

    let storage = Storage::bunny_storage_in("app-backups", "ny")
        .with_cloud_config(CloudStorageConfig::new(
            CloudCredentials::access_key("mock_bunny").unwrap(),
        ))
        .unwrap();
    assert!(storage.is_cloud_mock());
    assert_eq!(
        storage
            .signed_download("backups/latest.db", Duration::from_secs(60))
            .unwrap_err(),
        StorageError::Cloud(CloudError::Configuration)
    );
    assert!(matches!(
        storage.url("../escape"),
        Err(StorageError::Unsupported(_))
    ));
    assert!(matches!(
        Storage::bunny_storage("app-backups").url("../escape"),
        Err(StorageError::PathTraversal(_))
    ));
    #[cfg(feature = "storage-multipart")]
    {
        let limits = super::multipart::MultipartLimits::new(
            10 * 1024 * 1024,
            5 * 1024 * 1024,
            Duration::from_secs(600),
        )
        .unwrap();
        use base64::Engine as _;
        let encoded = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode([7u8; 32]);
        let key = super::multipart::MultipartKey::new(encoded).unwrap();
        assert!(matches!(
            storage.multipart("backups/latest.db", key, limits),
            Err(StorageError::Unsupported(_))
        ));
    }
}

#[test]
fn bunny_access_key_header_is_sensitive() {
    for method in [
        reqwest::Method::PUT,
        reqwest::Method::GET,
        reqwest::Method::DELETE,
    ] {
        let headers = super::client::bunny_headers("zone-password-123", &method).unwrap();
        let key = headers.get("accesskey").unwrap();
        assert_eq!(key, "zone-password-123");
        assert!(key.is_sensitive(), "{method}");
        assert!(!format!("{headers:?}").contains("zone-password-123"));
    }
    assert_eq!(
        super::client::bunny_headers("bad\nkey", &reqwest::Method::GET).unwrap_err(),
        CloudError::Configuration
    );
}

#[tokio::test]
async fn bunny_offline_mock_roundtrips_put_metadata_get_and_delete() {
    let storage = Storage::bunny_storage("app-backups")
        .with_cloud_config(CloudStorageConfig::new(
            CloudCredentials::access_key("").unwrap(),
        ))
        .unwrap();
    assert!(storage.is_cloud_mock());

    storage.put("db/snap.db", b"sqlite-bytes").await.unwrap();
    let meta = storage.metadata("db/snap.db").await.unwrap();
    assert_eq!(meta.size_bytes, 12);
    assert_eq!(storage.get("db/snap.db").await.unwrap(), b"sqlite-bytes");
    storage.delete("db/snap.db").await.unwrap();
    assert!(matches!(
        storage.get("db/snap.db").await,
        Err(StorageError::NotFound(_))
    ));
}

type RecordedContentTypes = Arc<Mutex<Vec<(String, Option<String>)>>>;

#[derive(Clone, Default)]
struct BunnyFixtureState {
    expected_key: String,
    objects: Arc<Mutex<BTreeMap<String, Vec<u8>>>>,
    content_types: RecordedContentTypes,
}

async fn handle_bunny_fixture(
    State(state): State<BunnyFixtureState>,
    method: axum::http::Method,
    uri: axum::http::Uri,
    headers: HeaderMap,
    body: Bytes,
) -> (StatusCode, HeaderMap, Vec<u8>) {
    let mut out_headers = HeaderMap::new();
    let supplied = headers
        .get("accesskey")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if supplied != state.expected_key {
        return (StatusCode::UNAUTHORIZED, out_headers, Vec::new());
    }
    let ct = headers
        .get(axum::http::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(ToString::to_string);
    state
        .content_types
        .lock()
        .unwrap()
        .push((method.to_string(), ct));

    let path = uri.path().to_string();
    if path.ends_with("/forbidden") {
        return (StatusCode::FORBIDDEN, out_headers, Vec::new());
    }
    match method {
        axum::http::Method::PUT => {
            state.objects.lock().unwrap().insert(path, body.to_vec());
            (StatusCode::CREATED, out_headers, Vec::new())
        }
        axum::http::Method::GET => {
            let guard = state.objects.lock().unwrap();
            let Some(bytes) = guard.get(&path) else {
                return (StatusCode::NOT_FOUND, out_headers, Vec::new());
            };
            out_headers.insert(
                axum::http::header::CONTENT_LENGTH,
                bytes.len().to_string().parse().unwrap(),
            );
            (StatusCode::OK, out_headers, bytes.clone())
        }
        axum::http::Method::HEAD => {
            let guard = state.objects.lock().unwrap();
            let Some(bytes) = guard.get(&path) else {
                return (StatusCode::NOT_FOUND, out_headers, Vec::new());
            };
            out_headers.insert(
                axum::http::header::CONTENT_LENGTH,
                bytes.len().to_string().parse().unwrap(),
            );
            (StatusCode::OK, out_headers, Vec::new())
        }
        axum::http::Method::DELETE => {
            let removed = state.objects.lock().unwrap().remove(&path);
            if removed.is_some() {
                let status = if path.ends_with("no-content.db") {
                    StatusCode::NO_CONTENT
                } else {
                    StatusCode::OK
                };
                (status, out_headers, Vec::new())
            } else {
                (StatusCode::NOT_FOUND, out_headers, Vec::new())
            }
        }
        _ => (StatusCode::METHOD_NOT_ALLOWED, out_headers, Vec::new()),
    }
}

#[tokio::test]
async fn bunny_loopback_protocol_put_201_get_head_delete_200_and_auth_failures() {
    let state = BunnyFixtureState {
        expected_key: "bunny-test-access-key".to_string(),
        objects: Arc::default(),
        content_types: Arc::default(),
    };
    let app = Router::new()
        .route("/{*path}", any(handle_bunny_fixture))
        .with_state(state.clone());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let storage = Storage::bunny_storage_in("my-zone", "de")
        .with_cloud_config(
            CloudStorageConfig::new(CloudCredentials::access_key("bunny-test-access-key").unwrap())
                .with_loopback_test_endpoint(format!("http://{addr}"))
                .unwrap(),
        )
        .unwrap();

    storage
        .put("backups/app.db", b"SQLite format 3\0")
        .await
        .unwrap();
    assert!(
        state
            .objects
            .lock()
            .unwrap()
            .contains_key("/my-zone/backups/app.db")
    );
    let meta = storage.metadata("backups/app.db").await.unwrap();
    assert_eq!(meta.size_bytes, 16);
    assert_eq!(
        storage.get("backups/app.db").await.unwrap(),
        b"SQLite format 3\0"
    );
    storage.delete("backups/app.db").await.unwrap();
    assert!(matches!(
        storage.get("backups/app.db").await,
        Err(StorageError::NotFound(_))
    ));
    assert!(matches!(
        storage.delete("backups/app.db").await,
        Err(StorageError::NotFound(_))
    ));

    // Verify PUT sent application/octet-stream while GET/HEAD/DELETE omitted content-type
    {
        let recorded = state.content_types.lock().unwrap();
        assert!(
            recorded
                .iter()
                .any(|(m, ct)| m == "PUT" && ct.as_deref() == Some("application/octet-stream"))
        );
        assert!(
            recorded
                .iter()
                .filter(|(m, _)| m != "PUT")
                .all(|(_, ct)| ct.is_none())
        );
    }

    // Verify 204 DELETE acceptance and non-2xx/non-404 status rejection (403)
    storage.put("backups/no-content.db", b"x").await.unwrap();
    storage.delete("backups/no-content.db").await.unwrap();
    assert_eq!(
        storage.put("backups/forbidden", b"x").await.unwrap_err(),
        StorageError::Cloud(CloudError::Rejected(403))
    );

    let unauthorized = Storage::bunny_storage_in("my-zone", "de")
        .with_cloud_config(
            CloudStorageConfig::new(CloudCredentials::access_key("wrong-key").unwrap())
                .with_loopback_test_endpoint(format!("http://{addr}"))
                .unwrap(),
        )
        .unwrap();
    assert_eq!(
        unauthorized.put("backups/app.db", b"x").await.unwrap_err(),
        StorageError::Cloud(CloudError::Rejected(401))
    );

    server.abort();
}
