//! `with_max_tokens` sends the output token limit on every request shape, and
//! a provider without it sends the 13.0 payloads unchanged.

use super::tests::{serve_once, serve_once_with_content_type};
use super::*;
use crate::ai::{AiCancellation, StreamingAiClient};
use std::sync::mpsc::Receiver;

const DONE: &str =
    r#"{"choices":[{"message":{"content":"{\"ok\":true}"},"finish_reason":"stop"}]}"#;
const STREAM: &str = "data: {\"choices\":[{\"delta\":{\"content\":\"ok\"}}]}\n\ndata: [DONE]\n\n";
const RESPONSES: &str = r#"{"status":"completed","output":[{"type":"message","content":[{"type":"output_text","text":"{\"ok\":true}"}]}]}"#;

fn sent(request: Receiver<String>) -> serde_json::Value {
    let request = request
        .recv_timeout(Duration::from_secs(2))
        .expect("captured request");
    let body = request
        .split_once("\r\n\r\n")
        .map(|(_, body)| body)
        .expect("request body exists");
    serde_json::from_str(body).expect("request body is JSON")
}

fn local(url: &str, max_tokens: Option<u32>) -> OpenAiCompatibleProvider {
    let provider = OpenAiCompatibleProvider::try_local(url, "local")
        .expect("loopback provider")
        .with_capabilities(
            OpenAiCompatibleCapabilities::chat_only()
                .with_vision()
                .with_json_mode()
                .with_json_schema()
                .with_streaming(),
        );
    match max_tokens {
        Some(limit) => provider.with_max_tokens(limit),
        None => provider,
    }
}

fn schema() -> StructuredOutputSchema {
    StructuredOutputSchema::new(
        "answer",
        serde_json::json!({"type": "object", "properties": {"ok": {"type": "boolean"}}}),
    )
    .expect("valid schema")
}

/// The `max_tokens` value of every chat request shape the provider sends.
async fn chat_limits(max_tokens: Option<u32>) -> Vec<serde_json::Value> {
    let mut limits = Vec::new();

    let (url, request) = serve_once(DONE, None);
    local(&url, max_tokens)
        .chat_with_usage(&[Message::user("x")])
        .await
        .expect("chat");
    limits.push(sent(request));

    let (url, request) = serve_once(DONE, None);
    local(&url, max_tokens)
        .prompt_json("x")
        .await
        .expect("json");
    limits.push(sent(request));

    let (url, request) = serve_once(DONE, None);
    local(&url, max_tokens)
        .structured_output("x", &schema())
        .await
        .expect("structured output");
    limits.push(sent(request));

    let (url, request) = serve_once(DONE, None);
    local(&url, max_tokens)
        .prompt_with_image("x", b"\x89PNG\r\n\x1a\n\x00")
        .await
        .expect("vision");
    limits.push(sent(request));

    let (url, request) = serve_once_with_content_type(STREAM, None, "text/event-stream");
    let mut sink = |_: &str| Ok(());
    StreamingAiClient::new(local(&url, max_tokens))
        .stream_prompt("x", &AiCancellation::new(), &mut sink)
        .await
        .expect("stream");
    limits.push(sent(request));

    limits
        .into_iter()
        .map(|body| {
            assert_eq!(body["model"], "local", "{body}");
            body.get("max_tokens")
                .cloned()
                .unwrap_or(serde_json::Value::Null)
        })
        .collect()
}

#[tokio::test]
async fn the_limit_is_sent_as_max_tokens_on_every_chat_request_shape() {
    assert_eq!(
        chat_limits(Some(256)).await,
        vec![serde_json::json!(256); 5]
    );
}

#[tokio::test]
async fn without_the_limit_no_request_carries_max_tokens() {
    assert_eq!(chat_limits(None).await, vec![serde_json::Value::Null; 5]);
}

#[tokio::test]
async fn a_zero_limit_is_raised_to_one() {
    let (url, request) = serve_once(DONE, None);
    local(&url, Some(0))
        .chat(&[Message::user("x")])
        .await
        .expect("chat");
    assert_eq!(sent(request)["max_tokens"], 1);
}

#[tokio::test]
async fn deepseek_responses_carry_the_limit_as_max_output_tokens() {
    let deepseek = |url: &str| {
        OpenAiCompatibleProvider::deepseek("sk-fixture")
            .expect("valid key")
            .with_test_base_url(url.trim_end_matches("/v1"))
    };

    let (url, request) = serve_once(RESPONSES, None);
    deepseek(&url)
        .with_max_tokens(512)
        .structured_output("x", &schema())
        .await
        .expect("structured output");
    let body = sent(request);
    assert_eq!(body["max_output_tokens"], 512);
    assert!(body.get("max_tokens").is_none(), "{body}");

    let (url, request) = serve_once(RESPONSES, None);
    deepseek(&url)
        .structured_output("x", &schema())
        .await
        .expect("structured output");
    assert!(sent(request).get("max_output_tokens").is_none());
}
