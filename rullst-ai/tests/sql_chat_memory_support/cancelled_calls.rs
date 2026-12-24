//! Calls cancelled while they use the database leave the memory's pool usable.

use rullst_ai::{ChatMemory, ChatMemoryConfig, ConversationId, SqlChatMemory};
use rullst_core::security::TenantContext;
use sqlx::AnyPool;
use std::time::Duration;

/// A connection can only be lost while a statement is prepared on it for the
/// first time, so this uses many new pools.
pub async fn exercise(database_url: &str) {
    for round in 0..20 {
        exercise_new_pool(database_url, round).await;
    }
}

async fn exercise_new_pool(database_url: &str, round: u64) {
    let config = ChatMemoryConfig::try_new(8, 1).expect("chat-memory config");
    let store = SqlChatMemory::connect(database_url, config)
        .await
        .expect("chat memory");
    store.prepare_schema().await.expect("chat-memory schema");
    let memory = store.clone();
    stop_waiting(round, move |number| {
        let memory = memory.clone();
        async move {
            let tenant = TenantContext::try_new("cancelled").expect("tenant");
            let conversation =
                ConversationId::try_new(format!("cancelled-{}", number % 40)).expect("ID");
            let _ = memory.ensure_conversation(&tenant, &conversation).await;
            if let Ok(history) = memory.history(&tenant, &conversation).await {
                let revision = history.revision();
                let _ = memory
                    .append_exchange(&tenant, &conversation, revision, "question", "answer")
                    .await;
            }
        }
    })
    .await;
    every_connection_is_usable(store.pool()).await;
    store.pool().close().await;
}

/// Callers that stop waiting after 0 to 12 ms, for 400 ms. A statement
/// dropped at the wrong moment leaves SQLx's MySQL driver waiting for packets
/// the server never sends, and without the pool's release hook that wait has
/// no end.
async fn stop_waiting<F>(round: u64, call: impl Fn(u64) -> F + Clone + Send + 'static)
where
    F: Future<Output = ()> + Send + 'static,
{
    let start = std::time::Instant::now();
    let mut callers = tokio::task::JoinSet::new();
    for caller in 0..32_u64 {
        let call = call.clone();
        callers.spawn(async move {
            let mut random = 0x9E37_79B9_7F4A_7C15 ^ ((caller + 1) * 7919 + round * 104_729);
            let mut number = caller * 1_000_000;
            while start.elapsed() < Duration::from_millis(400) {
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
