use super::*;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

fn subject(id: &str) -> BillingSubject {
    BillingSubject::try_new("workspace", id).expect("valid workspace subject")
}

fn request(subject: &BillingSubject, event_key: &str, units: u64, limit: u64) -> QuotaRequest {
    QuotaRequest::try_new(subject.clone(), "projects", event_key, units, limit)
        .expect("valid quota request")
}

#[test]
fn subjects_and_requests_are_bounded_and_redacted() {
    let tenant = TenantContext::try_new("school-17").expect("valid tenant");
    let tenant_subject = BillingSubject::from_tenant(&tenant).expect("tenant subject");
    assert_eq!(tenant_subject.kind(), "tenant");
    assert_eq!(tenant_subject.id(), "school-17");
    assert!(!format!("{tenant_subject:?}").contains("school-17"));

    assert!(BillingSubject::try_new("", "id").is_err());
    assert!(BillingSubject::try_new("workspace", "../other").is_err());
    assert!(QuotaRequest::try_new(subject("acme"), "projects", "event", 0, 10).is_err());
    assert!(QuotaRequest::try_new(subject("acme"), "projects", "event", 1, 0).is_err());
    assert!(QuotaRequest::try_new(subject("acme"), "bad feature", "event", 1, 1).is_err());

    let request = request(&subject("secret-workspace"), "secret-event", 1, 2);
    let debug = format!("{request:?}");
    assert!(!debug.contains("secret-workspace"));
    assert!(!debug.contains("secret-event"));
}

#[tokio::test]
async fn one_workspace_shares_usage_with_exact_replay_and_release() {
    let store = InMemoryQuotaStore::default();
    let workspace = subject("acme");
    let first_request = request(&workspace, "project-1", 2, 3);
    let first = store.reserve(&first_request).await.expect("first grant");
    assert!(!first.is_replay());
    assert_eq!(first.used_after(), 2);
    assert_eq!(store.usage(&workspace, "projects").await.unwrap(), 2);

    let replay = store.reserve(&first_request).await.expect("exact replay");
    assert!(replay.is_replay());
    assert_eq!(replay.used_after(), 2);
    assert_eq!(store.usage(&workspace, "projects").await.unwrap(), 2);

    let over_limit = store.reserve(&request(&workspace, "project-2", 2, 3)).await;
    assert_eq!(
        over_limit,
        Err(QuotaError::LimitExceeded {
            used: 2,
            requested: 2,
            limit: 3,
        })
    );
    assert_eq!(
        store.reserve(&request(&workspace, "project-1", 1, 3)).await,
        Err(QuotaError::IdempotencyConflict)
    );

    let other_workspace = subject("other-workspace");
    assert!(
        store
            .reserve(&request(&other_workspace, "project-1", 3, 3))
            .await
            .is_ok()
    );
    assert_eq!(store.usage(&workspace, "projects").await.unwrap(), 2);
    assert_eq!(store.usage(&other_workspace, "projects").await.unwrap(), 3);

    let forged = QuotaGrant {
        request: first.request().clone(),
        used_after: first.used_after(),
        claim_token: "00000000000000000000000000000000".to_string(),
        replay: false,
    };
    assert_eq!(store.release(&forged).await, Err(QuotaError::GrantMismatch));
    assert_eq!(store.usage(&workspace, "projects").await.unwrap(), 2);

    assert!(store.release(&first).await.expect("exact release"));
    assert_eq!(store.usage(&workspace, "projects").await.unwrap(), 0);
    assert!(!store.release(&first).await.expect("release replay"));
}

#[tokio::test]
async fn quota_gate_skips_replays_and_compensates_operation_failure() {
    let gate = QuotaGate::new(InMemoryQuotaStore::default());
    let workspace = subject("acme-gate");
    let calls = Arc::new(AtomicUsize::new(0));
    let first_request = request(&workspace, "create-1", 1, 1);
    let first_calls = Arc::clone(&calls);
    let first = gate
        .execute(&first_request, move || async move {
            first_calls.fetch_add(1, Ordering::SeqCst);
            Ok::<_, &'static str>("created")
        })
        .await
        .expect("first execution");
    assert!(matches!(first, QuotaExecution::Executed { .. }));

    let replay_calls = Arc::clone(&calls);
    let replay = gate
        .execute(&first_request, move || async move {
            replay_calls.fetch_add(1, Ordering::SeqCst);
            Ok::<_, &'static str>("duplicate")
        })
        .await
        .expect("safe replay");
    assert!(matches!(replay, QuotaExecution::Replay(_)));
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    let failing = request(&workspace, "replacement", 1, 2);
    let error = gate
        .execute(&failing, || async { Err::<(), _>("domain failure") })
        .await
        .expect_err("operation fails");
    assert!(matches!(
        error,
        QuotaExecutionError::Operation("domain failure")
    ));
    assert_eq!(gate.store().usage(&workspace, "projects").await.unwrap(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_members_cannot_overrun_the_shared_limit() {
    let store = InMemoryQuotaStore::default();
    let workspace = subject("concurrent-workspace");
    let mut tasks = tokio::task::JoinSet::new();
    for index in 0..32 {
        let task_store = store.clone();
        let task_subject = workspace.clone();
        tasks.spawn(async move {
            task_store
                .reserve(&request(
                    &task_subject,
                    &format!("member-operation-{index}"),
                    1,
                    7,
                ))
                .await
        });
    }
    let mut granted = 0;
    let mut denied = 0;
    while let Some(result) = tasks.join_next().await {
        match result.expect("quota task") {
            Ok(_) => granted += 1,
            Err(QuotaError::LimitExceeded { .. }) => denied += 1,
            Err(error) => panic!("unexpected quota error: {error}"),
        }
    }
    assert_eq!(granted, 7);
    assert_eq!(denied, 25);
    assert_eq!(store.usage(&workspace, "projects").await.unwrap(), 7);
}

#[cfg(feature = "quota-sql")]
async fn sqlite_store(label: &str) -> (SqlQuotaStore, std::path::PathBuf) {
    let (url, path) = sqlite_test_location(label);
    let store = SqlQuotaStore::connect(url)
        .await
        .expect("SQLite quota store");
    store.prepare_schema().await.expect("quota schema");
    (store, path)
}

#[cfg(feature = "quota-sql")]
fn sqlite_test_location(label: &str) -> (String, std::path::PathBuf) {
    let token = random_claim_token().expect("test file token");
    let directory = std::path::PathBuf::from("target").join("rullst-quota-tests");
    std::fs::create_dir_all(&directory).expect("create quota fixture directory");
    let path = directory.join(format!("rullst-quota-{label}-{token}.sqlite"));
    let portable_path = path.to_string_lossy().replace('\\', "/");
    (format!("sqlite://{portable_path}?mode=rwc"), path)
}

#[cfg(feature = "quota-sql")]
#[test]
fn sqlite_fixture_url_is_relative_and_portable() {
    let (url, path) = sqlite_test_location("portable");
    assert!(url.starts_with("sqlite://target/rullst-quota-tests/"));
    assert!(url.ends_with(".sqlite?mode=rwc"));
    assert!(!url.contains('\\'));
    assert!(path.is_relative());
}

#[cfg(feature = "quota-sql")]
async fn close_and_remove(store: SqlQuotaStore, path: &std::path::Path) {
    store.pool().close().await;
    std::fs::remove_file(path).expect("remove temporary quota database");
}

#[cfg(feature = "quota-sql")]
#[tokio::test]
async fn in_memory_sqlite_keeps_its_only_connection() {
    let store = SqlQuotaStore::connect("sqlite::memory:")
        .await
        .expect("SQLite quota store");
    let options = store.pool().options();
    assert_eq!(options.get_max_connections(), 1);
    assert_eq!(options.get_min_connections(), 1);
    assert_eq!(options.get_idle_timeout(), None);
    assert_eq!(options.get_max_lifetime(), None);
    store.pool().close().await;
}

#[cfg(feature = "quota-sql")]
#[tokio::test]
async fn sqlite_store_persists_replay_conflict_and_exact_release() {
    let (store, path) = sqlite_store("lifecycle").await;
    let workspace = subject("sql-workspace");
    let first_request = request(&workspace, "sql-event-1", 2, 3);
    let grant = store.reserve(&first_request).await.expect("SQL grant");
    assert!(!grant.is_replay());
    assert_eq!(grant.used_after(), 2);

    let replay = store.reserve(&first_request).await.expect("SQL replay");
    assert!(replay.is_replay());
    assert_eq!(
        store
            .reserve(&request(&workspace, "sql-event-1", 1, 3))
            .await,
        Err(QuotaError::IdempotencyConflict)
    );
    assert!(matches!(
        store
            .reserve(&request(&workspace, "sql-event-2", 2, 3))
            .await,
        Err(QuotaError::LimitExceeded { .. })
    ));
    assert!(store.release(&grant).await.expect("SQL release"));
    assert_eq!(store.usage(&workspace, "projects").await.unwrap(), 0);

    close_and_remove(store, &path).await;
}

#[cfg(feature = "quota-sql")]
#[tokio::test]
async fn caller_transaction_rolls_quota_and_domain_write_back_together() {
    let (store, path) = sqlite_store("transaction").await;
    rullst_orm::sqlx::query(
        "CREATE TABLE projects (id TEXT PRIMARY KEY NOT NULL, workspace_id TEXT NOT NULL)",
    )
    .execute(store.pool())
    .await
    .expect("project table");
    let workspace = subject("atomic-workspace");
    let quota_request = request(&workspace, "atomic-project", 1, 1);

    let mut transaction = store.begin().await.expect("begin transaction");
    store
        .reserve_with_transaction(&mut transaction, &quota_request)
        .await
        .expect("transactional reservation");
    rullst_orm::sqlx::query("INSERT INTO projects (id, workspace_id) VALUES (?, ?)")
        .bind("project-1")
        .bind(workspace.id())
        .execute(&mut *transaction)
        .await
        .expect("domain insert");
    transaction.rollback().await.expect("atomic rollback");

    assert_eq!(store.usage(&workspace, "projects").await.unwrap(), 0);
    let count = rullst_orm::sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM projects")
        .fetch_one(store.pool())
        .await
        .expect("project count");
    assert_eq!(count, 0);
    assert!(!store.reserve(&quota_request).await.unwrap().is_replay());

    close_and_remove(store, &path).await;
}

#[cfg(feature = "quota-sql")]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn sqlite_concurrent_reservations_enforce_the_limit() {
    let (store, path) = sqlite_store("concurrency").await;
    let workspace = subject("sql-concurrent-workspace");
    let mut tasks = tokio::task::JoinSet::new();
    for index in 0..12 {
        let task_store = store.clone();
        let task_subject = workspace.clone();
        tasks.spawn(async move {
            task_store
                .reserve(&request(
                    &task_subject,
                    &format!("sql-operation-{index}"),
                    1,
                    4,
                ))
                .await
        });
    }
    let mut granted = 0;
    let mut denied = 0;
    while let Some(result) = tasks.join_next().await {
        match result.expect("SQL quota task") {
            Ok(_) => granted += 1,
            Err(QuotaError::LimitExceeded { .. }) => denied += 1,
            Err(error) => panic!("unexpected SQL quota error: {error}"),
        }
    }
    assert_eq!(granted, 4);
    assert_eq!(denied, 8);
    assert_eq!(store.usage(&workspace, "projects").await.unwrap(), 4);

    close_and_remove(store, &path).await;
}

// Keys are case-sensitive on every store: nanoid/base62 tenant IDs or event
// keys that differ only by letter case must never share a counter or claim.
async fn assert_case_sensitive_keys(store: &impl QuotaStore) {
    let lower = subject("case-ab3x");
    let upper = subject("case-AB3X");
    for workspace in [&lower, &upper] {
        let grant = store
            .reserve(&request(workspace, "case-project", 1, 1))
            .await
            .expect("each tenant owns its limit");
        assert!(!grant.is_replay());
    }
    assert_eq!(store.usage(&lower, "projects").await.unwrap(), 1);
    assert_eq!(store.usage(&upper, "projects").await.unwrap(), 1);

    let workspace = subject("case-keys");
    for event_key in ["req-Ab", "req-aB"] {
        let grant = store
            .reserve(&request(&workspace, event_key, 1, 2))
            .await
            .expect("each event key is its own claim");
        assert!(!grant.is_replay());
    }
    assert_eq!(store.usage(&workspace, "projects").await.unwrap(), 2);
    let feature = QuotaRequest::try_new(workspace.clone(), "Projects", "req-Ab", 1, 1)
        .expect("valid quota request");
    assert!(!store.reserve(&feature).await.unwrap().is_replay());
    assert_eq!(store.usage(&workspace, "Projects").await.unwrap(), 1);
}

#[tokio::test]
async fn memory_keys_that_differ_only_by_case_stay_distinct() {
    assert_case_sensitive_keys(&InMemoryQuotaStore::default()).await;
}

#[cfg(feature = "quota-sql")]
#[tokio::test]
async fn sqlite_keys_that_differ_only_by_case_stay_distinct() {
    let (store, path) = sqlite_store("case").await;
    assert_case_sensitive_keys(&store).await;
    close_and_remove(store, &path).await;
}

#[test]
fn units_limits_and_identifiers_are_inclusive_bounds() {
    let largest = 9_223_372_036_854_775_807_u64;
    let request = QuotaRequest::try_new(subject("acme"), "projects", "event", largest, largest)
        .expect("largest signed 64-bit units and limit");
    assert_eq!((request.units(), request.limit()), (largest, largest));
    for (units, limit) in [(largest + 1, 1), (1, largest + 1)] {
        assert!(matches!(
            QuotaRequest::try_new(subject("acme"), "projects", "event", units, limit),
            Err(QuotaError::InvalidRequest(_))
        ));
    }
    assert!(BillingSubject::try_new("k".repeat(32), "id").is_ok());
    assert!(BillingSubject::try_new("k".repeat(33), "id").is_err());
}

#[tokio::test]
async fn debug_output_names_types_and_keeps_only_public_fields() {
    let workspace = subject("secret-workspace");
    let debug = format!("{workspace:?}");
    assert!(debug.starts_with("BillingSubject"), "{debug}");
    assert!(debug.contains("kind: \"workspace\""), "{debug}");
    let request = request(&workspace, "secret-event", 1, 2);
    let debug = format!("{request:?}");
    assert!(debug.starts_with("QuotaRequest"), "{debug}");
    assert!(debug.contains("subject: BillingSubject"), "{debug}");
    assert!(debug.contains("feature: \"projects\""), "{debug}");
    assert!(debug.contains("units: 1, limit: 2"), "{debug}");
    let store = InMemoryQuotaStore::default();
    assert_eq!(
        format!("{store:?}"),
        "InMemoryQuotaStore { state: [REDACTED] }"
    );
    let grant = store.reserve(&request).await.expect("grant");
    let debug = format!("{grant:?}");
    assert!(debug.starts_with("QuotaGrant"), "{debug}");
    assert!(debug.contains("used_after: 1"), "{debug}");
    assert!(debug.contains("replay: false"), "{debug}");
    assert!(!debug.contains("secret-"), "{debug}");
}

#[cfg(feature = "quota-sql")]
#[tokio::test]
async fn sql_store_debug_shows_only_the_backend() {
    let store = SqlQuotaStore::connect("sqlite::memory:")
        .await
        .expect("SQLite quota store");
    let debug = format!("{store:?}");
    assert!(debug.starts_with("SqlQuotaStore"), "{debug}");
    assert!(debug.contains("backend: Sqlite"), "{debug}");
    store.pool().close().await;
}

#[cfg(feature = "quota-sql")]
#[tokio::test]
async fn begin_on_a_closed_pool_is_storage_unavailable() {
    let store = SqlQuotaStore::connect("sqlite::memory:")
        .await
        .expect("SQLite quota store");
    store.pool().close().await;
    assert_eq!(
        store.begin().await.map(|_| ()),
        Err(QuotaError::StorageUnavailable)
    );
}

#[test]
fn claim_tokens_are_fresh_operating_system_randomness() {
    let first = random_claim_token().expect("claim token");
    let second = random_claim_token().expect("claim token");
    assert_eq!(first.len(), 32);
    assert!(first.bytes().all(|byte| byte.is_ascii_hexdigit()));
    assert_ne!(first, second);
}
