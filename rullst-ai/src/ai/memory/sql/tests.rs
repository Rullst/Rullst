use super::*;

// TM-AI-08: tenant isolation, atomic pairs, stale-writer rejection and erasure.
#[tokio::test]
async fn sqlite_history_is_atomic_tenant_bound_and_deletable() {
    let memory = SqlChatMemory::connect("sqlite::memory:", ChatMemoryConfig::default())
        .await
        .expect("SQLite memory");
    memory.prepare_schema().await.expect("chat schema");
    let tenant = TenantContext::try_new("tenant-sql").expect("tenant");
    let other = TenantContext::try_new("tenant-other").expect("other tenant");
    let conversation = ConversationId::try_new("chat-1").expect("conversation");
    memory
        .ensure_conversation(&tenant, &conversation)
        .await
        .expect("tenant conversation");
    memory
        .ensure_conversation(&other, &conversation)
        .await
        .expect("other conversation");

    let (first, second) = tokio::join!(
        memory.append_exchange(&tenant, &conversation, 0, "hello", "one"),
        memory.append_exchange(&tenant, &conversation, 0, "hello", "two")
    );
    assert!(matches!(
        (&first, &second),
        (Ok(2), Err(ChatMemoryError::RevisionConflict))
            | (Err(ChatMemoryError::RevisionConflict), Ok(2))
    ));
    let history = memory
        .history(&tenant, &conversation)
        .await
        .expect("tenant history");
    assert_eq!(history.revision(), 2);
    assert_eq!(history.entries().len(), 2);
    assert_eq!(
        memory
            .history(&other, &conversation)
            .await
            .expect("other history")
            .revision(),
        0
    );
    sqlx::query("PRAGMA foreign_keys = OFF")
        .execute(memory.pool())
        .await
        .expect("disable SQLite foreign keys for explicit-delete proof");
    assert!(
        memory
            .delete_conversation(&tenant, &conversation)
            .await
            .expect("delete conversation")
    );
    assert_eq!(
        memory.history(&tenant, &conversation).await,
        Err(ChatMemoryError::ConversationNotFound)
    );
    let remaining_messages: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM rullst_ai_chat_messages WHERE tenant_id = ? AND conversation_id = ?",
    )
    .bind(&tenant.tenant_id)
    .bind(conversation.as_str())
    .fetch_one(memory.pool())
    .await
    .expect("count orphaned messages");
    assert_eq!(remaining_messages, 0);
}

#[tokio::test]
async fn conversation_continues_after_retention_removed_every_message() {
    let memory = SqlChatMemory::connect("sqlite::memory:", ChatMemoryConfig::default())
        .await
        .expect("SQLite memory");
    memory.prepare_schema().await.expect("chat schema");
    let tenant = TenantContext::try_new("tenant-retention").expect("tenant");
    let conversation = ConversationId::try_new("chat-expired").expect("conversation");
    memory
        .ensure_conversation(&tenant, &conversation)
        .await
        .expect("conversation");
    memory
        .append_exchange(&tenant, &conversation, 0, "hello", "one")
        .await
        .expect("first exchange");
    sqlx::query("DELETE FROM rullst_ai_chat_messages WHERE created_at_epoch >= 0")
        .execute(memory.pool())
        .await
        .expect("host retention job");

    let history = memory
        .history(&tenant, &conversation)
        .await
        .expect("an expired window is not corruption");
    assert_eq!(history.revision(), 2);
    assert!(history.entries().is_empty());
    assert_eq!(
        memory
            .append_exchange(&tenant, &conversation, 2, "again", "two")
            .await,
        Ok(4)
    );
    let history = memory
        .history(&tenant, &conversation)
        .await
        .expect("history");
    assert_eq!(history.entries().len(), 2);
    assert_eq!(history.entries()[0].sequence(), 3);
}

#[tokio::test]
async fn in_memory_sqlite_keeps_its_only_connection() {
    let memory = SqlChatMemory::connect("sqlite::memory:", ChatMemoryConfig::default())
        .await
        .expect("SQLite memory");
    let options = memory.pool().options();
    assert_eq!(options.get_max_connections(), 1);
    assert_eq!(options.get_min_connections(), 1);
    assert_eq!(options.get_idle_timeout(), None);
    assert_eq!(options.get_max_lifetime(), None);
}

#[tokio::test]
async fn unsupported_database_urls_fail_before_network_io() {
    assert!(matches!(
        SqlChatMemory::connect("https://database.invalid", ChatMemoryConfig::default()).await,
        Err(ChatMemoryError::InvalidConfiguration(message))
            if message == "SQL chat memory requires a PostgreSQL, MySQL/MariaDB, or SQLite URL"
    ));
}

#[tokio::test]
async fn an_odd_or_negative_revision_is_refused_before_any_update() {
    let memory = SqlChatMemory::connect("sqlite::memory:", ChatMemoryConfig::default())
        .await
        .expect("SQLite memory");
    // A sessions table that existed before `prepare_schema`, without its
    // revision CHECK, keeps whatever revision it holds.
    sqlx::query(
        "CREATE TABLE rullst_ai_chat_sessions (tenant_id TEXT NOT NULL, conversation_id TEXT NOT NULL, conversation_revision INTEGER NOT NULL DEFAULT 0, created_at_epoch INTEGER NOT NULL, PRIMARY KEY (tenant_id, conversation_id))",
    )
    .execute(&memory.pool)
    .await
    .expect("pre-existing sessions table");
    memory.prepare_schema().await.expect("chat schema");
    let debug = format!("{memory:?}");
    assert!(
        debug.starts_with("SqlChatMemory") && debug.contains("Sqlite"),
        "{debug}"
    );

    let tenant = TenantContext::try_new("tenant-sql").expect("tenant");
    let conversation = ConversationId::try_new("chat-odd").expect("conversation");
    memory
        .ensure_conversation(&tenant, &conversation)
        .await
        .expect("conversation");
    for stored in [1_i64, -2] {
        sqlx::query("UPDATE rullst_ai_chat_sessions SET conversation_revision = ?")
            .bind(stored)
            .execute(&memory.pool)
            .await
            .expect("store a revision outside the contract");
        assert_eq!(
            memory
                .append_exchange(&tenant, &conversation, stored, "hello", "answer")
                .await,
            Err(ChatMemoryError::RevisionConflict)
        );
    }
}

#[tokio::test]
async fn non_orm_pools_skip_acquire_pings_and_ping_idle_remote_connections() {
    assert!(keep_if_healthy(Duration::from_millis(499), async { false }).await);
    assert!(!keep_if_healthy(Duration::from_millis(500), async { false }).await);
    assert!(keep_if_healthy(Duration::from_millis(500), async { true }).await);

    assert!(pings_idle_connections(SqlChatBackend::Postgres));
    assert!(pings_idle_connections(SqlChatBackend::Mysql));
    assert!(!pings_idle_connections(SqlChatBackend::Sqlite));

    let local = apply_liveness(AnyPoolOptions::new(), false);
    assert!(!local.get_test_before_acquire());

    let remote = apply_liveness(AnyPoolOptions::new(), true);
    assert!(!remote.get_test_before_acquire());
}

/// MariaDB can answer a stopped statement with zero rows and no error; a
/// trigger does the same here. That is neither another writer's revision nor
/// a conversation that does not exist.
#[tokio::test]
async fn a_statement_that_changed_nothing_is_a_storage_error() {
    let memory = SqlChatMemory::connect("sqlite::memory:", ChatMemoryConfig::default())
        .await
        .expect("SQLite memory");
    memory.prepare_schema().await.expect("chat schema");
    let tenant = TenantContext::try_new("tenant-stopped").expect("tenant");
    let conversation = ConversationId::try_new("chat-1").expect("conversation");
    let unknown = ConversationId::try_new("chat-2").expect("conversation");
    memory
        .ensure_conversation(&tenant, &conversation)
        .await
        .expect("conversation");
    memory
        .append_exchange(&tenant, &conversation, 0, "hello", "one")
        .await
        .expect("first exchange");
    for trigger in [
        "CREATE TRIGGER stopped_update BEFORE UPDATE ON rullst_ai_chat_sessions BEGIN SELECT RAISE(IGNORE); END",
        "CREATE TRIGGER stopped_delete BEFORE DELETE ON rullst_ai_chat_sessions BEGIN SELECT RAISE(IGNORE); END",
    ] {
        sqlx::query(trigger)
            .execute(memory.pool())
            .await
            .expect("trigger");
    }

    for (revision, error) in [
        (2, ChatMemoryError::StorageUnavailable),
        (0, ChatMemoryError::RevisionConflict),
    ] {
        let appended = memory
            .append_exchange(&tenant, &conversation, revision, "hello", "two")
            .await;
        assert_eq!(appended, Err(error));
    }
    assert_eq!(
        memory.delete_conversation(&tenant, &conversation).await,
        Err(ChatMemoryError::StorageUnavailable)
    );
    assert_eq!(
        memory.delete_conversation(&tenant, &unknown).await,
        Ok(false)
    );
    let history = memory
        .history(&tenant, &conversation)
        .await
        .expect("history");
    assert_eq!((history.revision(), history.entries().len()), (2, 2));
}
