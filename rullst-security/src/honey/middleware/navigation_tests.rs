//! Trap URLs opened by a person: refused, never banned.

use super::*;
use axum::{Router, routing::get};
use tower::ServiceExt;

fn trap_request(peer: &str, headers: &[(&str, &str)]) -> Request<Body> {
    let mut builder = Request::builder().uri("/.env");
    for (name, value) in headers {
        builder = builder.header(*name, *value);
    }
    let mut request = builder.body(Body::empty()).expect("valid request");
    request.extensions_mut().insert(ConnectInfo(
        peer.parse::<SocketAddr>().expect("valid socket address"),
    ));
    request
}

/// Sends one trap request and reports whether its peer was banned.
async fn banned_after(headers: &[(&str, &str)]) -> bool {
    let state = HoneypotState::new(vec!["/.env".to_string()]);
    let app = Router::new()
        .route("/{*path}", get(|| async { StatusCode::OK }))
        .layer(HoneypotLayer::new(state.clone()));
    let response = app
        .oneshot(trap_request("192.0.2.61:5000", headers))
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    state.is_banned("192.0.2.61")
}

#[tokio::test]
async fn a_link_the_visitor_opened_is_refused_without_a_ban() {
    // A link opened from a mail client, a chat application, a PDF or a QR
    // code, or an address typed into the browser: no initiating document,
    // started by the user.
    assert!(
        !banned_after(&[
            ("sec-fetch-site", "none"),
            ("sec-fetch-mode", "navigate"),
            ("sec-fetch-dest", "document"),
            ("sec-fetch-user", "?1"),
        ])
        .await
    );
    // Header values are compared without regard to ASCII case.
    assert!(
        !banned_after(&[
            ("sec-fetch-site", "none"),
            ("sec-fetch-mode", "Navigate"),
            ("sec-fetch-user", "?1"),
        ])
        .await
    );
}

#[tokio::test]
async fn a_navigation_needs_both_signals_to_avoid_the_ban() {
    let banned: [&[(&str, &str)]; 6] = [
        // A navigation without user activation.
        &[("sec-fetch-site", "none"), ("sec-fetch-mode", "navigate")],
        &[
            ("sec-fetch-site", "none"),
            ("sec-fetch-mode", "navigate"),
            ("sec-fetch-user", "?0"),
        ],
        // User activation on something that is not a navigation.
        &[("sec-fetch-site", "none"), ("sec-fetch-user", "?1")],
        &[
            ("sec-fetch-site", "none"),
            ("sec-fetch-mode", "no-cors"),
            ("sec-fetch-user", "?1"),
        ],
        // Near misses of the two values.
        &[
            ("sec-fetch-site", "none"),
            ("sec-fetch-mode", "navigate-x"),
            ("sec-fetch-user", "?1"),
        ],
        &[
            ("sec-fetch-site", "none"),
            ("sec-fetch-mode", "navigate"),
            ("sec-fetch-user", "?11"),
        ],
    ];
    for headers in banned {
        assert!(banned_after(headers).await, "{headers:?}");
    }
}
