//! Resend's 409 answers, from a loopback server.
#![allow(clippy::unwrap_used)]
use super::*;
use crate::error::MailFailureClass;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const RUNNING: &str = r#"{"statusCode":409,"name":"concurrent_idempotent_requests"}"#;
const CHANGED: &str = r#"{"statusCode":409,"name":"invalid_idempotent_request"}"#;

const OTHER: &str = r#"{"statusCode":409,"name":"resource_locked"}"#;

/// Answers one request with each `(status, body)` and returns the outcome of
/// one post and the requests received.
async fn exchange(
    answers: &[(u16, &'static str)],
    delivery_id: Option<&str>,
    pauses: usize,
) -> (Result<(), MailError>, Vec<String>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/emails", listener.local_addr().unwrap());
    let requests = Arc::new(Mutex::new(Vec::new()));
    let (seen, answers) = (requests.clone(), answers.to_vec());
    let server = tokio::spawn(async move {
        for (status, body) in answers {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = vec![0; 4_096];
            let length = socket.read(&mut request).await.unwrap();
            let request = String::from_utf8_lossy(&request[..length]).to_ascii_lowercase();
            seen.lock().unwrap().push(request);
            let length = body.len();
            let answer = format!(
                "HTTP/1.1 {status} X\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
            );
            socket.write_all(answer.as_bytes()).await.unwrap();
        }
    });
    let request = super::super::http::client().unwrap().post(url).body("m");
    let result = post(request, delivery_id, &vec![Duration::ZERO; pauses]).await;
    server.abort();
    let requests = requests.lock().unwrap().clone();
    (result, requests)
}

const ID: Option<&str> = Some("opaque_delivery_123456");

#[tokio::test]
async fn a_delivery_still_running_is_asked_again_with_the_same_id() {
    let answers = [(409, RUNNING), (409, RUNNING), (200, "{}")];
    let (result, requests) = exchange(&answers, ID, 2).await;
    assert_eq!(result, Ok(()));
    assert_eq!(requests.len(), 3);
    let header = "idempotency-key: opaque_delivery_123456";
    assert!(requests.iter().all(|request| request.contains(header)));
}

#[tokio::test]
async fn a_delivery_that_keeps_running_may_be_retried_but_not_elsewhere() {
    let answers = [(409, RUNNING), (409, RUNNING)];
    let (result, requests) = exchange(&answers, ID, 1).await;
    let error = result.unwrap_err();
    assert_eq!(error, MailError::DeliveryInProgress { provider: "resend" });
    assert_eq!(error.failure_class(), MailFailureClass::Transient);
    assert!(!error.is_failover_eligible());
    assert_eq!(requests.len(), 2);
}

#[tokio::test]
async fn other_refusals_are_not_repeated() {
    for (status, body, id) in [
        (409, CHANGED, ID),
        (409, OTHER, ID),
        (409, RUNNING, None),
        (422, RUNNING, ID),
    ] {
        let (result, requests) = exchange(&[(status, body)], id, 2).await;
        let error = result.unwrap_err();
        assert!(
            matches!(error, MailError::ProviderResponse { status: found, .. } if found == status),
            "{error:?}"
        );
        assert_eq!(error.failure_class(), MailFailureClass::Permanent);
        let changed = error.to_string().contains("used with other contents");
        assert_eq!(changed, body == CHANGED);
        assert_eq!(requests.len(), 1);
        let keyed = requests[0].contains("idempotency-key");
        assert_eq!(keyed, id.is_some());
    }
}
