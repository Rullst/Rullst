//! A replay claim that could not be released is logged: the provider's retry
//! of that delivery will be refused, and the event is lost unless someone acts.
//! One test in its own process, because it sets the process's subscriber.
#![cfg(all(feature = "webhook-sql", feature = "axum"))]

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::routing::post;
use rullst_capital::SqlWebhookReplayStore;
use rullst_capital::providers::StripeProvider;
use rullst_capital::webhook::{WebhookMiddlewareState, verify_webhook_with_state};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tower::ServiceExt as _;

#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Lines {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("log").extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn a_failed_release_is_logged_without_the_payload() {
    let lines = Lines::default();
    let writer = lines.clone();
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::ERROR)
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .init();

    let store = SqlWebhookReplayStore::connect("sqlite::memory:", 10, Duration::from_secs(60))
        .await
        .expect("replay store");
    store.prepare_schema().await.expect("replay schema");
    let state = WebhookMiddlewareState::local_mock_with_provider(
        Arc::new(StripeProvider::new("mock_api", "mock_signature")),
        Arc::new(store.clone()),
    )
    .with_retry_after_server_error();
    let app = Router::new()
        .route(
            "/webhook",
            post(move || async move {
                // The release that follows finds no table.
                rullst_orm::sqlx::query("DROP TABLE rullst_webhook_replay_claims")
                    .execute(store.pool())
                    .await
                    .expect("drop");
                StatusCode::INTERNAL_SERVER_ERROR
            }),
        )
        .layer(axum::middleware::from_fn_with_state(
            state,
            verify_webhook_with_state,
        ));
    let payload = serde_json::json!({
        "type": "customer.subscription.updated",
        "data": { "object": {
            "object": "subscription",
            "id": "sub_logged",
            "customer": "cus_logged",
            "customer_email": "logged@example.com",
            "items": { "has_more": false, "data": [{ "price": { "id": "price_1" } }] },
            "status": "active",
            "current_period_end": 1_900_000_000_i64
        } }
    });
    let request = Request::post("/webhook")
        .header("stripe-signature", "mock_signature")
        .body(Body::from(payload.to_string()))
        .expect("request");
    let response = app.oneshot(request).await.expect("response");
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);

    let mut log = String::new();
    for _ in 0..100 {
        log = String::from_utf8(lines.0.lock().expect("log").clone()).expect("UTF-8");
        if !log.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(log.contains("releasing the replay claim"), "{log}");
    assert!(log.contains("Webhook replay store is unavailable"), "{log}");
    for private in ["logged@example.com", "cus_logged", "sub_logged"] {
        assert!(!log.contains(private), "{log}");
    }
}
