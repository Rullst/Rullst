//! Calls cancelled while they use the database leave a store's pool usable.

#[cfg(feature = "webhook-sql")]
use rullst_capital::SqlWebhookReplayStore;
use rullst_capital::{BillingSubject, QuotaRequest, QuotaStore as _, SqlQuotaStore};
use rullst_orm::sqlx::{self, AnyPool};
use std::time::Duration;

pub async fn exercise(database_url: &str) {
    let store = SqlQuotaStore::connect(database_url).await.expect("quotas");
    store.prepare_schema().await.expect("quota schema");
    let quotas = store.clone();
    stop_waiting(move |number| {
        let store = quotas.clone();
        async move {
            let subject = BillingSubject::try_new("workspace", format!("cancelled-{}", number % 3))
                .expect("subject");
            let request =
                QuotaRequest::try_new(subject, "seats", format!("cancelled-{number}"), 1, 60)
                    .expect("request");
            if let Ok(grant) = store.reserve(&request).await {
                let _ = store.release(&grant).await;
            }
        }
    })
    .await;
    every_connection_is_usable(store.pool()).await;
    store.pool().close().await;

    #[cfg(feature = "webhook-sql")]
    {
        let store = SqlWebhookReplayStore::connect(database_url, 100_000, Duration::from_secs(600))
            .await
            .expect("replay store");
        store.prepare_schema().await.expect("replay schema");
        let claims = store.clone();
        stop_waiting(move |number| {
            let store = claims.clone();
            async move {
                let key = format!("evt_cancelled_{number}");
                let _ = store.check_and_record_event_key("stripe", &key).await;
            }
        })
        .await;
        every_connection_is_usable(store.pool()).await;
        store.close().await;
    }
}

/// Callers that stop waiting after 0 to 12 ms, for 3 seconds. A statement
/// dropped at the wrong moment leaves SQLx's MySQL driver waiting for packets
/// the server never sends, and without the pool's release hook that wait has
/// no end: no connection of a pool of five is usable after this load.
async fn stop_waiting<F>(call: impl Fn(u64) -> F + Clone + Send + 'static)
where
    F: Future<Output = ()> + Send + 'static,
{
    let start = std::time::Instant::now();
    let mut callers = tokio::task::JoinSet::new();
    for caller in 0..32_u64 {
        let call = call.clone();
        callers.spawn(async move {
            let mut random = 0x9E37_79B9_7F4A_7C15 ^ ((caller + 1) * 7919);
            let mut number = caller * 1_000_000;
            while start.elapsed() < Duration::from_secs(3) {
                random ^= random << 13;
                random ^= random >> 7;
                random ^= random << 17;
                number += 1;
                let limit = Duration::from_micros(random % 12_000);
                let _ = tokio::time::timeout(limit, call(number)).await;
            }
        });
    }
    while let Some(caller) = callers.join_next().await {
        caller.expect("caller");
    }
}

/// Takes every connection of the pool at once.
async fn every_connection_is_usable(pool: &AnyPool) {
    let mut connections = Vec::new();
    for number in 0..pool.options().get_max_connections() {
        let mut connection = pool
            .acquire()
            .await
            .unwrap_or_else(|error| panic!("connection {number}: {error}"));
        let answer = sqlx::query_scalar::<_, i64>("SELECT CAST(? AS SIGNED)")
            .bind(i64::from(number))
            .fetch_one(&mut *connection)
            .await
            .expect("answer");
        assert_eq!(answer, i64::from(number));
        connections.push(connection);
    }
}
