//! How the HTTP Scout providers wait for indexing (13.1): closer polls by
//! default, and the opt-in `without_indexing_wait`, against a loopback
//! fixture.
#![cfg(feature = "scout-http")]
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::HashMap;
use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::extract::{Path, RawQuery, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use rullst_orm::{AlgoliaEngine, ElasticsearchEngine, MeilisearchEngine, SearchEngine};
use serde_json::{Value, json};

#[derive(Default)]
struct Fixture {
    /// Status polls per task.
    polls: Mutex<HashMap<u64, usize>>,
    /// Query strings of the Elasticsearch writes.
    queries: Mutex<Vec<Option<String>>>,
}

impl Fixture {
    fn polls(&self, task: u64) -> usize {
        self.polls.lock().unwrap().get(&task).copied().unwrap_or(0)
    }
}

/// Index `slow` gets task 1 (Algolia: 11), pending for three polls; any
/// other index gets task 2 (Algolia: 12), which fails.
fn task_of(index: &str) -> u64 {
    if index == "slow" { 1 } else { 2 }
}

fn status(fixture: &Fixture, task: u64, pending: &str, done: &str, failed: &str) -> Value {
    let mut polls = fixture.polls.lock().unwrap();
    let count = polls.entry(task).or_default();
    *count += 1;
    let state = match (task % 10, *count) {
        (1, 1..=3) => pending,
        (1, _) => done,
        _ => failed,
    };
    json!({ "status": state })
}

async fn meili_documents(Path(index): Path<String>) -> Json<Value> {
    Json(json!({ "taskUid": task_of(&index) }))
}

async fn meili_delete(Path((index, _id)): Path<(String, i32)>) -> Json<Value> {
    Json(json!({ "taskUid": task_of(&index) }))
}

async fn meili_task(State(fixture): State<Arc<Fixture>>, Path(task): Path<u64>) -> Json<Value> {
    Json(status(&fixture, task, "processing", "succeeded", "failed"))
}

async fn algolia_upsert(Path((index, _id)): Path<(String, i32)>) -> Json<Value> {
    // Algolia task ids are offset so they do not share Meilisearch's counters.
    Json(json!({ "taskID": task_of(&index) + 10 }))
}

async fn algolia_task(
    State(fixture): State<Arc<Fixture>>,
    Path((_index, task)): Path<(String, u64)>,
) -> Json<Value> {
    // Algolia has no failed state: an unknown one ends the wait with an error.
    Json(status(&fixture, task, "notPublished", "published", "lost"))
}

async fn elastic_write(
    State(fixture): State<Arc<Fixture>>,
    RawQuery(query): RawQuery,
) -> Json<Value> {
    fixture.queries.lock().unwrap().push(query);
    Json(json!({ "result": "updated" }))
}

async fn serve(fixture: Arc<Fixture>) -> String {
    let router = Router::new()
        .route("/indexes/{index}/documents", post(meili_documents))
        .route(
            "/indexes/{index}/documents/{id}",
            axum::routing::delete(meili_delete),
        )
        .route("/tasks/{task}", get(meili_task))
        .route(
            "/1/indexes/{index}/{id}",
            put(algolia_upsert).delete(algolia_upsert),
        )
        .route("/1/indexes/{index}/task/{task}", get(algolia_task))
        .route(
            "/{index}/_doc/{id}",
            put(elastic_write).delete(elastic_write),
        )
        .with_state(fixture);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    endpoint
}

async fn polled(fixture: &Fixture, task: u64, count: usize) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while fixture.polls(task) < count {
        assert!(Instant::now() < deadline, "task {task} was not polled");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

/// Collects what `tracing` writes while a test runs.
#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<u8>>>);

impl Write for Captured {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Captured {
    fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }
}

#[tokio::test]
async fn a_pending_task_is_polled_again_within_milliseconds() {
    let fixture = Arc::new(Fixture::default());
    let endpoint = serve(fixture.clone()).await;
    let meili = MeilisearchEngine::local(&endpoint).unwrap();
    let algolia = AlgoliaEngine::with_endpoint(&endpoint, "APP123", "algolia-key").unwrap();
    assert!(meili.waits_for_indexing() && algolia.waits_for_indexing());

    // Three pending answers cost 10 + 20 + 40 ms of sleep; 13.0 slept 300 ms.
    let started = Instant::now();
    meili.update("slow", 1, json!({})).await.expect("indexed");
    assert_eq!(fixture.polls(1), 4);
    algolia
        .update("slow", 1, json!({}))
        .await
        .expect("published");
    assert_eq!(fixture.polls(11), 4);
    assert!(
        started.elapsed() < Duration::from_millis(500),
        "two waits took {:?}",
        started.elapsed()
    );
    // A failed task still fails the call that waits for it.
    assert!(meili.update("broken", 1, json!({})).await.is_err());
    assert!(algolia.delete("broken", 1).await.is_err());
}

#[tokio::test]
async fn without_the_wait_a_call_returns_once_the_task_is_accepted() {
    let fixture = Arc::new(Fixture::default());
    let endpoint = serve(fixture.clone()).await;
    let meili = MeilisearchEngine::local(&endpoint)
        .unwrap()
        .without_indexing_wait();
    let algolia = AlgoliaEngine::with_endpoint(&endpoint, "APP123", "algolia-key")
        .unwrap()
        .without_indexing_wait();
    assert!(!meili.waits_for_indexing() && !algolia.waits_for_indexing());
    let logs = Captured::default();
    let writer = logs.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::WARN)
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);

    // The test runtime has one thread, so no watcher has run when the call
    // returns; each then follows its task to the end.
    meili.update("slow", 1, json!({})).await.expect("accepted");
    assert_eq!(fixture.polls(1), 0);
    algolia
        .update("slow", 1, json!({}))
        .await
        .expect("accepted");
    assert_eq!(fixture.polls(11), 0);
    polled(&fixture, 1, 4).await;
    polled(&fixture, 11, 4).await;

    // A task that fails is reported by the watcher, not by the call.
    meili.delete("broken", 1).await.expect("accepted");
    algolia
        .update("broken", 1, json!({}))
        .await
        .expect("accepted");
    polled(&fixture, 2, 1).await;
    polled(&fixture, 12, 1).await;
    let deadline = Instant::now() + Duration::from_secs(10);
    while logs
        .text()
        .matches("Scout indexing task did not finish")
        .count()
        < 2
    {
        assert!(Instant::now() < deadline, "no warning: {}", logs.text());
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let text = logs.text();
    assert!(text.contains("provider=\"Meilisearch\"") && text.contains("index=\"broken\""));
    assert!(text.contains("provider=\"Algolia\"") && text.contains("task=12"));
    assert!(!text.contains("algolia-key"));
}

#[tokio::test]
async fn elasticsearch_drops_the_refresh_wait_only_when_asked() {
    let fixture = Arc::new(Fixture::default());
    let endpoint = serve(fixture.clone()).await;
    let waiting = ElasticsearchEngine::local(&endpoint).unwrap();
    let eager = ElasticsearchEngine::local(&endpoint)
        .unwrap()
        .without_indexing_wait();
    assert!(waiting.waits_for_indexing() && !eager.waits_for_indexing());
    waiting.update("articles", 1, json!({})).await.unwrap();
    waiting.delete("articles", 1).await.unwrap();
    eager.update("articles", 1, json!({})).await.unwrap();
    eager.delete("articles", 1).await.unwrap();
    let wait = Some("refresh=wait_for".to_string());
    assert_eq!(
        *fixture.queries.lock().unwrap(),
        [wait.clone(), wait, None, None]
    );
}

#[test]
fn offline_engines_report_the_default_wait() {
    assert!(MeilisearchEngine::offline().waits_for_indexing());
    assert!(AlgoliaEngine::offline().waits_for_indexing());
    assert!(ElasticsearchEngine::offline().waits_for_indexing());
    assert!(
        !MeilisearchEngine::offline()
            .without_indexing_wait()
            .waits_for_indexing()
    );
}
