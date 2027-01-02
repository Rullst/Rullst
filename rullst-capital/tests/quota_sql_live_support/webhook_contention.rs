//! Webhook claims and releases while others run. A release that InnoDB refused
//! would leave the claim of a failed delivery behind, so the provider's retry
//! would be refused as a replay and the event lost.

use super::contention::{CALLS, at_once, wide_pool};
use axum::Router;
use axum::body::{Body, Bytes};
use axum::http::{Request, StatusCode};
use axum::routing::post;
use rullst_capital::providers::StripeProvider;
use rullst_capital::webhook::{WebhookMiddlewareState, verify_webhook_with_state};
use rullst_capital::{CapitalError, SqlWebhookBackend, SqlWebhookReplayStore};
use rullst_orm::sqlx::{self, Any, AnyPool, Transaction};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tower::ServiceExt;

const ROUNDS: usize = 100;

pub async fn exercise(database_url: &str) {
    let pool = wide_pool(database_url).await;
    let store = SqlWebhookReplayStore::from_pool(
        pool.clone(),
        SqlWebhookBackend::Mysql,
        100_000,
        Duration::from_secs(600),
    )
    .expect("webhook store");
    store.prepare_schema().await.expect("webhook schema");
    a_deadlocked_release_is_repeated(&store, &pool).await;
    calls_at_once_are_never_refused(&store, &pool).await;
    store.close().await;
}

/// An application whose claims are released after a server error.
fn application<F>(
    store: &SqlWebhookReplayStore,
    handler: impl Fn(Bytes) -> F + Clone + Send + Sync + 'static,
) -> Router
where
    F: Future<Output = StatusCode> + Send + 'static,
{
    let state = WebhookMiddlewareState::local_mock_with_provider(
        Arc::new(StripeProvider::new("mock_api", "mock_signature")),
        Arc::new(store.clone()),
    )
    .with_retry_after_server_error();
    Router::new()
        .route("/webhook", post(handler))
        .layer(axum::middleware::from_fn_with_state(
            state,
            verify_webhook_with_state,
        ))
}

async fn deliver(app: &Router, event: &str) -> StatusCode {
    let payload = serde_json::json!({
        "type": "customer.subscription.updated",
        "data": { "object": {
            "object": "subscription",
            "id": event,
            "customer": "cus_contention",
            "customer_email": "contention@example.com",
            "items": { "has_more": false, "data": [{ "price": { "id": "price_1" } }] },
            "status": "active",
            "current_period_end": 1_900_000_000_i64
        } }
    });
    let request = Request::post("/webhook")
        .header("stripe-signature", "mock_signature")
        .body(Body::from(payload.to_string()))
        .expect("request");
    let response = app.clone().oneshot(request).await;
    response.expect("response").status()
}

/// Delivers again until the event is accepted. The release runs in a task of
/// its own, and until it ends the retry is a replay.
async fn is_accepted_again(app: &Router, event: &str) -> bool {
    for _ in 0..100 {
        match deliver(app, event).await {
            StatusCode::NO_CONTENT => return true,
            StatusCode::CONFLICT => tokio::time::sleep(Duration::from_millis(20)).await,
            status => panic!("{event}: {status}"),
        }
    }
    false
}

/// A transaction that holds the claim's index entry and then asks for its row,
/// which the release waiting for that entry has locked. The transaction has
/// written more, so InnoDB rolls the release back.
async fn a_deadlocked_release_is_repeated(store: &SqlWebhookReplayStore, pool: &AnyPool) {
    // `cancelled_calls` leaves thousands of claims, as many as the machine is
    // fast. `fetch_one` below reads one row, so with more rows than the
    // connection buffers hold the server never locks the last entry, this
    // delivery's, and the release has nothing to wait for.
    sqlx::query("DELETE FROM rullst_webhook_replay_claims")
        .execute(pool)
        .await
        .expect("earlier claims");
    let other: Arc<tokio::sync::Mutex<Option<Transaction<'static, Any>>>> = Arc::default();
    let app = {
        let (other, pool) = (Arc::clone(&other), pool.clone());
        application(store, move |_| {
            let (other, pool) = (Arc::clone(&other), pool.clone());
            async move {
                let mut other = other.lock().await;
                if other.is_some() {
                    return StatusCode::NO_CONTENT;
                }
                let mut transaction = pool.begin().await.expect("other transaction");
                for row in 0..50 {
                    sqlx::query("INSERT INTO rullst_webhook_replay_claims (provider, replay_hash, accepted_at, expires_at) VALUES ('other', ?, 1, 2)")
                        .bind(format!("{row}"))
                        .execute(&mut *transaction)
                        .await
                        .expect("other row");
                }
                sqlx::query("SELECT expires_at FROM rullst_webhook_replay_claims FORCE INDEX (rullst_webhook_replay_expiry) WHERE expires_at > 2 LOCK IN SHARE MODE")
                    .fetch_one(&mut *transaction)
                    .await
                    .expect("the claim's index entry");
                *other = Some(transaction);
                StatusCode::INTERNAL_SERVER_ERROR
            }
        })
    };
    assert_eq!(
        deliver(&app, "sub_deadlock").await,
        StatusCode::INTERNAL_SERVER_ERROR
    );
    let mut transaction = other.lock().await.take().expect("other transaction");
    let mut waiting = 0;
    for _ in 0..50 {
        // InnoDB answers from a cache until 100 ms pass without a query.
        tokio::time::sleep(Duration::from_millis(250)).await;
        waiting = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM information_schema.innodb_trx WHERE trx_state = 'LOCK WAIT'",
        )
        .fetch_one(pool)
        .await
        .expect("waiting transactions");
        if waiting > 0 {
            break;
        }
    }
    assert_eq!(waiting, 1, "the release waits for the index entry");
    sqlx::query(
        "SELECT accepted_at FROM rullst_webhook_replay_claims WHERE provider = 'stripe' FOR UPDATE",
    )
    .fetch_one(&mut *transaction)
    .await
    .expect("InnoDB ends the release instead");
    transaction.rollback().await.expect("other rollback");
    // The handler accepts from now on.
    let next = pool.begin().await.expect("placeholder");
    *other.lock().await = Some(next);
    assert!(
        is_accepted_again(&app, "sub_deadlock").await,
        "the release was lost"
    );
}

/// Claims of new and repeated events while older claims expire, and
/// deliveries whose handler failed first.
async fn calls_at_once_are_never_refused(store: &SqlWebhookReplayStore, pool: &AnyPool) {
    // Fails the first delivery of every payload.
    let seen = Arc::new(Mutex::new(HashSet::<Bytes>::new()));
    let app = application(store, move |body| {
        let first = seen.lock().expect("seen payloads").insert(body);
        async move {
            if first {
                StatusCode::INTERNAL_SERVER_ERROR
            } else {
                StatusCode::NO_CONTENT
            }
        }
    });
    for round in 0..ROUNDS {
        for expired in 0..8 {
            sqlx::query("INSERT INTO rullst_webhook_replay_claims (provider, replay_hash, accepted_at, expires_at) VALUES ('stripe', ?, 1, 2)")
                .bind(format!("{round}-{expired}"))
                .execute(pool)
                .await
                .expect("expired claim");
        }
        let claims = (0..CALLS).map(|call| {
            let store = store.clone();
            // Two calls for each event.
            let key = format!("evt_contention_{round}_{}", call / 2);
            async move { store.check_and_record_event_key("stripe", &key).await }
        });
        let deliveries = (0..CALLS).map(|call| {
            let (app, event) = (app.clone(), format!("sub_{round}_{call}"));
            async move {
                let first = deliver(&app, &event).await;
                assert_eq!(first, StatusCode::INTERNAL_SERVER_ERROR, "{event}");
                assert!(is_accepted_again(&app, &event).await, "{event}: lost");
            }
        });
        let (claims, _) = tokio::join!(at_once(claims), at_once(deliveries));
        let accepted = claims.iter().filter(|claim| claim.is_ok()).count();
        assert_eq!(accepted, CALLS / 2, "round {round}");
        for claim in claims {
            assert!(
                matches!(claim, Ok(()) | Err(CapitalError::WebhookReplay(_))),
                "round {round}: {claim:?}"
            );
        }
    }
}
