//! The opt-in partial reply of the Anthropic and OpenAI-compatible providers:
//! off by default, returned marked truncated only by `chat_with_usage`, and
//! offered by the offline mocks too.
use super::transport_tests::{compatible, serve, success};
use super::{anthropic::AnthropicProvider, openai_compatible::OpenAiCompatibleProvider};
use crate::ai::{AiError, AiProvider, Message};
use std::time::Duration;

fn anthropic(endpoint: String) -> AnthropicProvider {
    AnthropicProvider::new("fixture-api-key")
        .with_base_url(endpoint)
        .with_request_timeout(Duration::from_secs(3))
}

fn anthropic_body(stop_reason: &str) -> String {
    format!(
        r#"{{"content":[{{"type":"text","text":"partial"}}],"stop_reason":"{stop_reason}","usage":{{"input_tokens":3,"output_tokens":5}}}}"#
    )
}

fn compatible_body(finish_reason: &str) -> String {
    format!(
        r#"{{"choices":[{{"message":{{"content":"partial"}},"finish_reason":"{finish_reason}"}}],"usage":{{"prompt_tokens":3,"completion_tokens":5}}}}"#
    )
}

fn assert_incomplete(result: Result<impl std::fmt::Debug, AiError>, reason: &str) {
    assert!(
        matches!(&result, Err(AiError::ApiError(message))
            if message.contains("incomplete") && message.contains(reason)),
        "expected an incomplete-reply error naming {reason}, got {result:?}"
    );
}

fn hello() -> [Message; 1] {
    [Message::user("hello")]
}

#[tokio::test]
async fn anthropic_returns_a_marked_partial_reply_only_when_opted_in() {
    // Default (13.0 behaviour): the truncated reply is an error.
    let (endpoint, server) = serve(success(&anthropic_body("max_tokens"))).await;
    let result = anthropic(endpoint).chat_with_usage(&hello()).await;
    assert!(server.await.unwrap().is_some());
    assert_incomplete(result, "max_tokens");

    // Opted in: chat_with_usage returns the partial text, marked, with usage.
    let (endpoint, server) = serve(success(&anthropic_body("max_tokens"))).await;
    let reply = anthropic(endpoint)
        .with_truncated_replies()
        .chat_with_usage(&hello())
        .await
        .unwrap();
    assert!(server.await.unwrap().is_some());
    assert_eq!(reply.text(), "partial");
    assert!(reply.is_truncated());
    assert_eq!(
        reply.usage().and_then(|usage| usage.output_tokens()),
        Some(5)
    );

    // Plain-text methods cannot carry the mark and still fail.
    let (endpoint, server) = serve(success(&anthropic_body("max_tokens"))).await;
    let result = anthropic(endpoint)
        .with_truncated_replies()
        .chat(&hello())
        .await;
    assert!(server.await.unwrap().is_some());
    assert_incomplete(result, "max_tokens");

    // Other incomplete replies stay errors; a complete reply is unmarked.
    for stop_reason in ["model_context_window_exceeded", "refusal"] {
        let (endpoint, server) = serve(success(&anthropic_body(stop_reason))).await;
        let result = anthropic(endpoint)
            .with_truncated_replies()
            .chat_with_usage(&hello())
            .await;
        assert!(server.await.unwrap().is_some());
        assert_incomplete(result, stop_reason);
    }
    let (endpoint, server) = serve(success(&anthropic_body("end_turn"))).await;
    let reply = anthropic(endpoint)
        .with_truncated_replies()
        .chat_with_usage(&hello())
        .await
        .unwrap();
    assert!(server.await.unwrap().is_some());
    assert!(!reply.is_truncated());

    // The limit can be reached before any text block.
    let body = r#"{"content":[{"type":"thinking","thinking":""}],"stop_reason":"max_tokens"}"#;
    let (endpoint, server) = serve(success(body)).await;
    let reply = anthropic(endpoint)
        .with_truncated_replies()
        .chat_with_usage(&hello())
        .await
        .unwrap();
    assert!(server.await.unwrap().is_some());
    assert_eq!((reply.text(), reply.is_truncated()), ("", true));

    // A complete reply without text is still an error.
    let body = r#"{"content":[{"type":"thinking","thinking":""}],"stop_reason":"end_turn"}"#;
    let (endpoint, server) = serve(success(body)).await;
    let result = anthropic(endpoint)
        .with_truncated_replies()
        .chat_with_usage(&hello())
        .await;
    assert!(server.await.unwrap().is_some());
    assert!(
        matches!(&result, Err(AiError::ApiError(message)) if message.contains("no text content")),
        "{result:?}"
    );
}

#[tokio::test]
async fn compatible_returns_a_marked_partial_reply_only_when_opted_in() {
    let (endpoint, server) = serve(success(&compatible_body("length"))).await;
    let result = compatible(&endpoint).chat_with_usage(&hello()).await;
    assert!(server.await.unwrap().is_some());
    assert_incomplete(result, "finish_reason length");

    let (endpoint, server) = serve(success(&compatible_body("length"))).await;
    let reply = compatible(&endpoint)
        .with_truncated_replies()
        .chat_with_usage(&hello())
        .await
        .unwrap();
    assert!(server.await.unwrap().is_some());
    assert_eq!(reply.text(), "partial");
    assert!(reply.is_truncated());
    assert_eq!(
        reply.usage().and_then(|usage| usage.output_tokens()),
        Some(5)
    );

    let (endpoint, server) = serve(success(&compatible_body("length"))).await;
    let result = compatible(&endpoint)
        .with_truncated_replies()
        .prompt("hello")
        .await;
    assert!(server.await.unwrap().is_some());
    assert_incomplete(result, "finish_reason length");

    let (endpoint, server) = serve(success(&compatible_body("content_filter"))).await;
    let result = compatible(&endpoint)
        .with_truncated_replies()
        .chat_with_usage(&hello())
        .await;
    assert!(server.await.unwrap().is_some());
    assert_incomplete(result, "content_filter");

    let (endpoint, server) = serve(success(&compatible_body("stop"))).await;
    let reply = compatible(&endpoint)
        .with_truncated_replies()
        .chat_with_usage(&hello())
        .await
        .unwrap();
    assert!(server.await.unwrap().is_some());
    assert!(!reply.is_truncated());

    let body = r#"{"choices":[{"message":{"content":null},"finish_reason":"length"}]}"#;
    let (endpoint, server) = serve(success(body)).await;
    let reply = compatible(&endpoint)
        .with_truncated_replies()
        .chat_with_usage(&hello())
        .await
        .unwrap();
    assert!(server.await.unwrap().is_some());
    assert_eq!((reply.text(), reply.is_truncated()), ("", true));

    let body = r#"{"choices":[{"message":{"content":null},"finish_reason":"stop"}]}"#;
    let (endpoint, server) = serve(success(body)).await;
    let result = compatible(&endpoint)
        .with_truncated_replies()
        .chat_with_usage(&hello())
        .await;
    assert!(server.await.unwrap().is_some());
    assert!(
        matches!(&result, Err(AiError::ApiError(message)) if message.contains("no message content")),
        "{result:?}"
    );
}

#[tokio::test]
async fn anthropic_mock_cuts_a_reply_longer_than_the_limit_when_opted_in() {
    let full = AnthropicProvider::new("mock_key")
        .with_max_tokens(3)
        .chat_with_usage(&hello())
        .await
        .unwrap();
    assert!(!full.is_truncated());
    assert!(full.text().starts_with("Mock response from Anthropic"));

    let provider = AnthropicProvider::new("mock_key")
        .with_max_tokens(3)
        .with_truncated_replies();
    let reply = provider.chat_with_usage(&hello()).await.unwrap();
    assert_eq!(reply.text(), "Mock response from");
    assert!(reply.is_truncated());
    assert_incomplete(provider.chat(&hello()).await, "max_tokens");

    let roomy = AnthropicProvider::new("mock_key").with_truncated_replies();
    let reply = roomy.chat_with_usage(&hello()).await.unwrap();
    assert!(!reply.is_truncated());
    assert_eq!(reply.text(), full.text());
    assert_eq!(roomy.chat(&hello()).await.unwrap(), full.text());
}

#[tokio::test]
async fn compatible_mock_cuts_a_reply_longer_than_the_limit_when_opted_in() {
    let mock = || OpenAiCompatibleProvider::mock("fixture-model").unwrap();
    let full = mock()
        .with_max_tokens(3)
        .chat_with_usage(&hello())
        .await
        .unwrap();
    assert!(!full.is_truncated());

    let provider = mock().with_max_tokens(3).with_truncated_replies();
    let reply = provider.chat_with_usage(&hello()).await.unwrap();
    assert_eq!(reply.text(), "Mock response from");
    assert!(reply.is_truncated());
    assert_incomplete(provider.chat(&hello()).await, "finish_reason length");

    // Without a limit nothing is cut.
    let unlimited = mock().with_truncated_replies();
    let reply = unlimited.chat_with_usage(&hello()).await.unwrap();
    assert!(!reply.is_truncated());
    assert_eq!(reply.text(), full.text());
}
