//! A retry the outbox times out on is judged by the delivery's state.
use super::*;
use rullst_messaging::{
    MessagingKeyring, MessagingStorageKey, SystemClock,
    webhooks::{WebhookConfig, WebhookDestination, WebhookSigningKey},
};
use rullst_orm::_sqlx::{Connection, SqliteConnection};
use std::path::{Path, PathBuf};

async fn outbox(label: &str) -> (WebhookOutbox, PathBuf, String) {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "rullst-nexus-retry-{label}-{}-{nonce}.sqlite",
        std::process::id()
    ));
    let url = format!("sqlite://{}?mode=rwc", path.display());
    let destination = WebhookDestination::loopback_test("http://127.0.0.1:9/hook").unwrap();
    let config = WebhookConfig::new("retry-ns", destination, 100).unwrap();
    let signing = WebhookSigningKey::new("k1", "mock_test_key").unwrap();
    let keyring = MessagingKeyring::new(MessagingStorageKey::try_new("s1", [0x44_u8; 32]).unwrap());
    let outbox = WebhookOutbox::open(url, config, signing, keyring, SystemClock)
        .await
        .unwrap();
    let receipt = outbox
        .enqueue("evt-1", "invoice.failed", br#"{}"#.to_vec())
        .await
        .unwrap();
    (outbox, path, receipt.id().as_str().to_string())
}

async fn connect(path: &Path) -> SqliteConnection {
    SqliteConnection::connect(&format!("sqlite://{}", path.display()))
        .await
        .unwrap()
}

async fn mark_dead(path: &Path, delivery_id: &str) {
    let mut connection = connect(path).await;
    rullst_orm::_sqlx::query(
        "UPDATE rullst_messaging_deliveries
         SET state = 'dead', available_at_ms = NULL, ack_token = NULL,
             consumer_name = NULL, lease_expires_at_ms = NULL,
             attempt = 3, failure_code = 'webhook.receiver_500',
             dead_lettered_at_ms = 1700000000000
         WHERE sequence IN (
             SELECT sequence FROM rullst_messaging_messages WHERE message_id = ?
         )",
    )
    .bind(delivery_id)
    .execute(&mut connection)
    .await
    .unwrap();
}

/// Holds the outbox's write lock, so the retry waits until the outbox's
/// own 10-second deadline stops it.
async fn retry_while_locked(
    outbox: &WebhookOutbox,
    path: &Path,
    id: &str,
) -> Result<(), WebhookError> {
    let mut lock = connect(path).await;
    rullst_orm::_sqlx::query("BEGIN IMMEDIATE")
        .execute(&mut lock)
        .await
        .unwrap();
    let result = retry_result(outbox, id).await;
    rullst_orm::_sqlx::query("ROLLBACK")
        .execute(&mut lock)
        .await
        .unwrap();
    result
}

fn cleanup(path: &Path) {
    for suffix in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
    }
}

#[tokio::test]
async fn a_timeout_on_a_dead_delivery_is_reported() {
    let (outbox, path, id) = outbox("dead").await;
    mark_dead(&path, &id).await;
    assert!(matches!(
        retry_while_locked(&outbox, &path, &id).await,
        Err(WebhookError::Timeout)
    ));
    assert_eq!(is_queued(&outbox, &id).await, Some(false));
    cleanup(&path);
}

#[tokio::test]
async fn a_timeout_on_a_queued_delivery_counts_as_queued() {
    let (outbox, path, id) = outbox("queued").await;
    assert_eq!(is_queued(&outbox, &id).await, Some(true));
    assert!(retry_while_locked(&outbox, &path, &id).await.is_ok());
    cleanup(&path);
}

#[tokio::test]
async fn other_answers_are_kept_and_unknown_deliveries_are_not_queued() {
    let (outbox, path, id) = outbox("answers").await;
    // Not dead: the outbox refuses it without waiting.
    assert!(matches!(
        retry_result(&outbox, &id).await,
        Err(WebhookError::InvalidLease)
    ));
    mark_dead(&path, &id).await;
    assert!(retry_result(&outbox, &id).await.is_ok());
    assert_eq!(is_queued(&outbox, "no-such-delivery").await, None);
    cleanup(&path);
}
