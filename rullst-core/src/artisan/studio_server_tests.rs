//! Routes of the legacy Studio router.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use tower::ServiceExt;

async fn call(method: &str, uri: &str) -> axum::response::Response {
    from([127, 0, 0, 1], method, uri, &[("host", "127.0.0.1:5555")]).await
}

async fn from(
    peer: [u8; 4],
    method: &str,
    uri: &str,
    headers: &[(&str, &str)],
) -> axum::response::Response {
    let mut request = Request::builder().method(method).uri(uri);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    local_studio()
        .layer(axum::extract::connect_info::MockConnectInfo(
            std::net::SocketAddr::from((peer, 50_000)),
        ))
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap()
}

#[tokio::test]
async fn only_a_direct_loopback_client_naming_a_loopback_host_is_answered() {
    const LOCAL: [u8; 4] = [127, 0, 0, 1];
    for host in ["127.0.0.1:5555", "localhost:5555", "[::1]:5555"] {
        let response = from(LOCAL, "GET", "/studio", &[("host", host)]).await;
        assert_eq!(response.status(), StatusCode::OK, "{host}");
    }
    let good = ("host", "127.0.0.1:5555");
    for (peer, headers) in [
        (LOCAL, vec![("host", "studio.example:5555")]),
        (LOCAL, vec![("host", "app.localhost:5555")]),
        (LOCAL, vec![("host", "localhost.:5555")]),
        (LOCAL, vec![]),
        ([192, 0, 2, 1], vec![good]),
        (LOCAL, vec![good, ("x-forwarded-for", "192.0.2.1")]),
        (LOCAL, vec![good, ("forwarded", "for=192.0.2.1")]),
        (LOCAL, vec![good, ("x-real-ip", "192.0.2.1")]),
        (LOCAL, vec![good, ("via", "1.1 proxy")]),
        (LOCAL, vec![good, ("origin", "https://studio.example")]),
    ] {
        for (method, uri) in [
            ("GET", "/"),
            ("GET", "/studio"),
            ("GET", "/studio/telemetry"),
            ("GET", "/studio/unknown"),
            ("POST", "/studio/api/seeders/run"),
        ] {
            let response = from(peer, method, uri, &headers).await;
            assert_eq!(
                response.status(),
                StatusCode::FORBIDDEN,
                "{method} {uri} {headers:?}"
            );
        }
    }
}

/// Over a real socket, where the peer address comes from the connection.
#[tokio::test]
async fn the_served_studio_knows_its_peer() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let free = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = free.local_addr().unwrap();
    drop(free);
    let server = tokio::spawn(serve_studio_at(address));
    for (version, host, expected) in [
        ("1.1", "127.0.0.1", "200"),
        ("1.1", "studio.example", "403"),
        ("1.0", "127.0.0.1", "403"),
    ] {
        let mut stream = loop {
            if let Ok(stream) = tokio::net::TcpStream::connect(address).await {
                break stream;
            }
            assert!(!server.is_finished(), "the Studio could not serve");
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        };
        let request =
            format!("GET /studio HTTP/{version}\r\nHost: {host}:5555\r\nConnection: close\r\n\r\n");
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).await.unwrap();
        assert!(
            response.starts_with(&format!("HTTP/{version} {expected}")),
            "{version} {host}: {response}"
        );
    }
    server.abort();
}

#[tokio::test]
async fn the_root_redirects_and_registry_actions_are_not_implemented() {
    let root = call("GET", "/").await;
    assert_eq!(root.status(), StatusCode::PERMANENT_REDIRECT);
    assert_eq!(root.headers()[header::LOCATION], "/studio");

    for (uri, operation) in [
        ("/studio/api/migrations/run", "run migrations"),
        ("/studio/api/migrations/rollback", "roll back migrations"),
        ("/studio/api/seeders/run", "run seeders"),
    ] {
        let response = call("POST", uri).await;
        assert_eq!(response.status(), StatusCode::NOT_IMPLEMENTED, "{uri}");
        let body = axum::body::to_bytes(response.into_body(), 4096)
            .await
            .unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["success"], false);
        assert_eq!(
            json["message"],
            format!(
                "Studio cannot {operation} without an explicitly supplied application registry; use the project CLI"
            )
        );
    }
    assert_eq!(
        call("GET", "/studio/unknown").await.status(),
        StatusCode::NOT_FOUND
    );
}
