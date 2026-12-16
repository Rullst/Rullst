//! A non-streaming reply that stopped at the output token limit or was
//! withheld by a content filter fails, on every OpenAI-compatible request
//! shape and on DeepSeek's `/responses`, instead of returning the partial text.

use super::tests::serve_once;
use super::*;

const LENGTH: &str = r#"{"choices":[{"message":{"content":"partial"},"finish_reason":"length"}]}"#;
const FILTERED: &str =
    r#"{"choices":[{"message":{"content":"partial"},"finish_reason":"content_filter"}]}"#;
const LENGTH_MESSAGE: &str = "OpenAI-compatible reply is incomplete: the reply reached the output \
                              token limit (finish_reason length)";

/// A loopback provider declaring every request shape these tests send.
fn local(url: &str) -> OpenAiCompatibleProvider {
    OpenAiCompatibleProvider::try_local(url, "local")
        .expect("loopback provider")
        .with_capabilities(
            OpenAiCompatibleCapabilities::chat_only()
                .with_vision()
                .with_json_mode()
                .with_json_schema(),
        )
}

fn schema() -> StructuredOutputSchema {
    StructuredOutputSchema::new(
        "answer",
        serde_json::json!({
            "type": "object",
            "properties": {"ok": {"type": "boolean"}},
            "required": ["ok"]
        }),
    )
    .expect("valid schema")
}

fn assert_length_error(result: Result<String, AiError>) {
    match result {
        Err(AiError::ApiError(message)) => assert_eq!(message, LENGTH_MESSAGE),
        other => panic!("expected the finish_reason length error, got {other:?}"),
    }
}

#[tokio::test]
async fn chat_replies_cut_at_the_limit_or_withheld_are_errors() {
    let (url, _request) = serve_once(LENGTH, None);
    assert_length_error(local(&url).chat(&[Message::user("x")]).await);

    let (url, _request) = serve_once(FILTERED, None);
    let error = local(&url)
        .chat_with_usage(&[Message::user("x")])
        .await
        .expect_err("withheld reply");
    assert!(
        matches!(
            &error,
            AiError::ApiError(message) if message == "OpenAI-compatible reply is incomplete: a \
                content filter withheld part of the reply (finish_reason content_filter)"
        ),
        "{error:?}"
    );

    // A reply that ended normally is still returned.
    let (url, _request) = serve_once(
        r#"{"choices":[{"message":{"content":"done"},"finish_reason":"stop"}]}"#,
        None,
    );
    assert_eq!(
        local(&url)
            .chat(&[Message::user("x")])
            .await
            .expect("reply"),
        "done"
    );
}

#[tokio::test]
async fn every_non_streaming_request_shape_rejects_a_truncated_reply() {
    let (url, _request) = serve_once(LENGTH, None);
    assert_length_error(local(&url).prompt("x").await);

    let (url, _request) = serve_once(LENGTH, None);
    assert_length_error(local(&url).prompt_json("x").await);

    let (url, _request) = serve_once(LENGTH, None);
    assert_length_error(local(&url).structured_output("x", &schema()).await);

    let (url, _request) = serve_once(LENGTH, None);
    assert_length_error(
        local(&url)
            .prompt_with_image("x", b"\x89PNG\r\n\x1a\n\x00")
            .await,
    );
}

#[tokio::test]
async fn deepseek_chat_and_responses_reject_incomplete_replies() {
    let deepseek = |url: &str| {
        OpenAiCompatibleProvider::deepseek("sk-fixture")
            .expect("valid key")
            .with_test_base_url(url.trim_end_matches("/v1"))
    };
    let (url, _request) = serve_once(LENGTH, None);
    let error = deepseek(&url)
        .chat(&[Message::user("x")])
        .await
        .expect_err("truncated reply");
    assert!(
        matches!(
            &error,
            AiError::ApiError(message) if message == "DeepSeek reply is incomplete: the reply \
                reached the output token limit (finish_reason length)"
        ),
        "{error:?}"
    );

    for (body, shown) in [
        (
            r#"{"status":"incomplete","incomplete_details":{"reason":"max_output_tokens"},"output":[{"type":"message","content":[{"type":"output_text","text":"{\"ok\":"}]}]}"#,
            "max_output_tokens",
        ),
        (
            r#"{"status":"incomplete","incomplete_details":{"reason":"content_filter"},"output":[]}"#,
            "content_filter",
        ),
        // A reason that is not a short identifier is not echoed.
        (
            r#"{"status":"incomplete","incomplete_details":{"reason":"bad reason!"},"output":[]}"#,
            "unknown",
        ),
        (r#"{"status":"incomplete","output":[]}"#, "unknown"),
    ] {
        let (url, _request) = serve_once(body, None);
        let error = deepseek(&url)
            .structured_output("x", &schema())
            .await
            .expect_err("incomplete structured output");
        assert!(
            matches!(
                &error,
                AiError::ApiError(message) if message == &format!(
                    "DeepSeek reply is incomplete (status incomplete, reason {shown})"
                )
            ),
            "{error:?}"
        );
    }

    let (url, _request) = serve_once(
        r#"{"status":"completed","output":[{"type":"message","content":[{"type":"output_text","text":"{\"ok\":true}"}]}]}"#,
        None,
    );
    assert_eq!(
        deepseek(&url)
            .structured_output("x", &schema())
            .await
            .expect("completed structured output"),
        r#"{"ok":true}"#
    );
}
