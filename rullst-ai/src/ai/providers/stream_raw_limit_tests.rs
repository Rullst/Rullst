//! The raw byte limit of a streamed response, measured against the event
//! shapes the providers document.
//!
//! Each shape below is one text event as the provider's streaming reference
//! shows it, with realistic identifier lengths; `TEXT` stands for the text
//! of the event. No shape was recorded from a live call.
//!
//! - OpenAI: <https://platform.openai.com/docs/api-reference/chat-streaming>
//!   (`usage` is `null` on every text chunk when usage is requested, and
//!   `obfuscation` is sent unless the request turns it off).
//! - DeepSeek: <https://api-docs.deepseek.com/api/create-chat-completion>.
//! - Ollama: <https://github.com/ollama/ollama/blob/main/docs/openai.md>.
//! - Anthropic: <https://docs.anthropic.com/en/docs/build-with-claude/streaming>.
//! - Gemini: <https://ai.google.dev/api/generate-content#method:-models.streamgeneratecontent>.

use super::{
    anthropic::AnthropicProvider,
    gemini::GeminiProvider,
    openai_compatible::{OpenAiCompatibleCapabilities, OpenAiCompatibleProvider},
    sse::{MAX_STREAM_RESPONSE_BYTES, stream_response_limit},
};
use crate::ai::{
    AiCancellation, AiError, Message, StreamLimits, StreamSummary, StreamingAiClient,
    StreamingAiProvider,
};
use std::{
    io::{Read, Write},
    net::TcpListener,
    thread,
    time::Duration,
};

const OPENAI: &str = "data: {\"id\":\"chatcmpl-B9MHDbslfkBeAs8l4bebGdFOJ6PeG\",\"object\":\"chat.completion.chunk\",\"created\":1741570283,\"model\":\"gpt-4o-mini-2024-07-18\",\"service_tier\":\"default\",\"system_fingerprint\":\"fp_06737a9306\",\"choices\":[{\"index\":0,\"delta\":{\"content\":\"TEXT\"},\"logprobs\":null,\"finish_reason\":null}],\"usage\":null,\"obfuscation\":\"aB3dE5gH7jK9mN\"}\n\n";
const DEEPSEEK: &str = "data: {\"id\":\"1f633d8bfc032625086f14113c411638\",\"choices\":[{\"index\":0,\"delta\":{\"content\":\"TEXT\",\"role\":\"assistant\"},\"finish_reason\":null,\"logprobs\":null}],\"created\":1718345013,\"model\":\"deepseek-chat\",\"system_fingerprint\":\"fp_a49d71b8a1\",\"object\":\"chat.completion.chunk\",\"usage\":null}\n\n";
const OLLAMA: &str = "data: {\"id\":\"chatcmpl-474\",\"object\":\"chat.completion.chunk\",\"created\":1732627676,\"model\":\"llama3.2\",\"system_fingerprint\":\"fp_ollama\",\"choices\":[{\"index\":0,\"delta\":{\"role\":\"assistant\",\"content\":\"TEXT\"},\"finish_reason\":null}]}\n\n";
const ANTHROPIC: &str = "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"TEXT\"}}\n\n";
const GEMINI: &str = "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"TEXT\"}],\"role\":\"model\"},\"index\":0}],\"usageMetadata\":{\"promptTokenCount\":8,\"candidatesTokenCount\":1,\"totalTokenCount\":9,\"promptTokensDetails\":[{\"modality\":\"TEXT\",\"tokenCount\":8}]},\"modelVersion\":\"gemini-2.5-flash\",\"responseId\":\"mAitaLmkHPPlz7IPvtfUqQ4\"}\r\n\r\n";

const COMPATIBLE_END: &str = "data: {\"choices\":[{\"index\":0,\"delta\":{},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n";
const ANTHROPIC_END: &str = "data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"}}\n\ndata: {\"type\":\"message_stop\"}\n\n";
const GEMINI_END: &str =
    "data: {\"candidates\":[{\"content\":{\"parts\":[]},\"finishReason\":\"STOP\"}]}\n\n";

const CHUNK_LIMIT: usize = 65_536;
const OUTPUT_LIMIT: usize = 2_097_152;
const MIB: usize = 1_048_576;

/// Bytes of one event of `shape` around its text.
fn envelope(shape: &str) -> usize {
    shape.len() - "TEXT".len()
}

fn event(shape: &str, text: &str) -> String {
    // Only the first `TEXT` is the text; Gemini's shape also names a modality.
    shape.replacen("\"TEXT\"", &format!("\"{text}\""), 1)
}

#[test]
fn the_limit_is_one_kibibyte_for_each_chunk_of_the_chunk_limit() {
    assert_eq!(MAX_STREAM_RESPONSE_BYTES, 67_108_864);
    assert_eq!(MAX_STREAM_RESPONSE_BYTES, CHUNK_LIMIT * 1_024);
}

fn limits(chunks: usize, chunk_bytes: usize, output_bytes: usize) -> StreamLimits {
    StreamLimits::try_new(chunks, chunk_bytes, output_bytes).expect("valid limits")
}

#[test]
fn smaller_caller_limits_lower_the_limit_down_to_two_mebibytes() {
    // 1 KiB for each chunk plus the text, between 2 MiB and 64 MiB.
    assert_eq!(stream_response_limit(StreamLimits::default()), 67_108_864);
    assert_eq!(
        stream_response_limit(limits(60_000, 65_536, 2_097_152)),
        63_537_152
    );
    assert_eq!(
        stream_response_limit(limits(2_048, 65_536, 2_097_152)),
        4_194_304
    );
    assert_eq!(
        stream_response_limit(limits(1_024, 1_024, 1_048_576)),
        2_097_152
    );
    assert_eq!(stream_response_limit(limits(1, 1, 1)), 2_097_152);
}

#[test]
fn the_documented_shapes_have_these_envelopes() {
    assert_eq!(
        [OPENAI, DEEPSEEK, OLLAMA, ANTHROPIC, GEMINI].map(envelope),
        [332, 280, 222, 115, 303]
    );
    // With a four-byte token in each event, the 2 MiB limit that applied to
    // streams until 13.1 ended a reply after this many events.
    assert_eq!(
        [OPENAI, DEEPSEEK, OLLAMA, ANTHROPIC, GEMINI].map(|shape| 2 * MIB / (envelope(shape) + 4)),
        [6_241, 7_384, 9_279, 17_623, 6_831]
    );
}

#[test]
fn a_reply_at_the_chunk_and_output_limits_fits_in_every_shape() {
    for shape in [OPENAI, DEEPSEEK, OLLAMA, ANTHROPIC, GEMINI] {
        // 65,536 chunks of 32 bytes are the 2 MiB output limit.
        let plain = (envelope(shape) + OUTPUT_LIMIT / CHUNK_LIMIT) * CHUNK_LIMIT;
        // A server that writes every character as a `\uXXXX` escape sends
        // six bytes for one: 192 for 32.
        let escaped = (envelope(shape) + 6 * OUTPUT_LIMIT / CHUNK_LIMIT) * CHUNK_LIMIT;
        assert!(plain < escaped && escaped < MAX_STREAM_RESPONSE_BYTES);
    }
    // The chattiest shape: 22.75 MiB, or 32.75 MiB when all is escaped.
    assert_eq!((332 + 32) * CHUNK_LIMIT, 23_855_104);
    assert_eq!((332 + 192) * CHUNK_LIMIT, 34_340_864);
}

/// Reads one request, then answers with `head` and `body` and closes.
fn serve(head: String, body: Vec<u8>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("fixture binds");
    let address = listener.local_addr().expect("fixture address");
    thread::spawn(move || {
        let Ok((mut stream, _)) = listener.accept() else {
            return;
        };
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let mut request = Vec::new();
        let mut buffer = [0_u8; 4_096];
        while let Ok(read) = stream.read(&mut buffer) {
            if read == 0 {
                return;
            }
            request.extend_from_slice(&buffer[..read]);
            let Some(end) = request.windows(4).position(|bytes| bytes == b"\r\n\r\n") else {
                continue;
            };
            let length = String::from_utf8_lossy(&request[..end])
                .to_ascii_lowercase()
                .lines()
                .find_map(|line| line.strip_prefix("content-length: ")?.trim().parse().ok())
                .unwrap_or(0_usize);
            if request.len() >= end + 4 + length {
                break;
            }
        }
        // A client that stopped reading ends the script.
        let _ = stream
            .write_all(head.as_bytes())
            .and_then(|()| stream.write_all(&body));
    });
    format!("http://{address}")
}

fn sse(body: String) -> String {
    serve(
        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n"
            .to_string(),
        body.into_bytes(),
    )
}

fn compatible(url: &str) -> OpenAiCompatibleProvider {
    OpenAiCompatibleProvider::try_local(format!("{url}/v1"), "local")
        .expect("loopback provider")
        .with_capabilities(OpenAiCompatibleCapabilities::chat_only().with_streaming())
}

/// Streams one prompt under the default limits.
async fn stream<P: StreamingAiProvider>(provider: P) -> Result<(StreamSummary, usize), AiError> {
    stream_within(provider, StreamLimits::default()).await
}

/// Streams one prompt and returns the summary and a checksum of the text.
async fn stream_within<P: StreamingAiProvider>(
    provider: P,
    limits: StreamLimits,
) -> Result<(StreamSummary, usize), AiError> {
    let client = StreamingAiClient::new(provider).with_limits(limits);
    let mut letters = 0;
    let mut sink = |chunk: &str| {
        letters += chunk.bytes().filter(|byte| *byte == b'x').count();
        Ok(())
    };
    let summary = tokio::time::timeout(
        Duration::from_secs(60),
        client.stream_chat(&[Message::user("hi")], &AiCancellation::new(), &mut sink),
    )
    .await
    .expect("the stream ends")?;
    Ok((summary, letters))
}

#[tokio::test]
async fn the_chattiest_shape_streams_a_reply_at_both_limits() {
    let text = "x".repeat(32);
    let body = event(OPENAI, &text).repeat(CHUNK_LIMIT) + COMPATIBLE_END;
    assert_eq!(body.len(), 23_855_104 + COMPATIBLE_END.len());
    let (summary, letters) = stream(compatible(&sse(body)))
        .await
        .expect("a reply at the chunk and output limits completes");
    assert_eq!(
        (summary.chunks(), summary.output_bytes(), letters),
        (65_536, 2_097_152, 2_097_152)
    );
}

#[tokio::test]
async fn one_chunk_or_one_byte_past_the_output_limits_still_fails() {
    let short = event(OPENAI, &"x".repeat(31));
    let body = short.repeat(CHUNK_LIMIT + 1) + COMPATIBLE_END;
    let error = stream(compatible(&sse(body))).await.expect_err("65,537");
    assert!(
        matches!(
            error,
            AiError::StreamProtocol("output chunk count exceeds its limit")
        ),
        "{error:?}"
    );

    let text = "x".repeat(32);
    let body = event(OPENAI, &text).repeat(CHUNK_LIMIT - 1)
        + &event(OPENAI, &"x".repeat(33))
        + COMPATIBLE_END;
    let error = stream(compatible(&sse(body))).await.expect_err("one byte");
    assert!(
        matches!(
            error,
            AiError::StreamProtocol("output bytes exceed their limit")
        ),
        "{error:?}"
    );
}

#[tokio::test]
async fn anthropic_and_gemini_streams_pass_two_mebibytes_of_raw_bytes() {
    let text = "x".repeat(32);
    for (shape, events) in [(ANTHROPIC, 20_000), (GEMINI, 9_000)] {
        let body = event(shape, &text).repeat(events);
        assert!(body.len() > 2 * MIB + MIB / 2, "{}", body.len());
        let result = if shape == ANTHROPIC {
            let url = sse(body + ANTHROPIC_END);
            stream(AnthropicProvider::new("sk-test").with_base_url(url)).await
        } else {
            let url = sse(body + GEMINI_END);
            stream(GeminiProvider::new("g-test").with_base_url(url)).await
        };
        let (summary, letters) = result.expect("a long reply completes");
        assert_eq!(
            (summary.chunks(), summary.output_bytes(), letters),
            (events, events * 32, events * 32)
        );
    }
}

/// A response that declares `length` bytes and sends one short event.
fn declared(length: usize) -> String {
    serve(
        format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n"
        ),
        b": short\n\n".to_vec(),
    )
}

#[tokio::test]
async fn every_transport_refuses_a_declared_length_past_the_limit() {
    const PAST: &str = "declared response length exceeds the stream byte limit";
    // The default limits, then a caller's own: 60,000 KiB plus 2 MiB of text.
    for (within, limit) in [
        (StreamLimits::default(), 67_108_864),
        (limits(60_000, 65_536, 2_097_152), 63_537_152),
    ] {
        for provider in 0..3 {
            let run = |length: usize| async move {
                let url = declared(length);
                match provider {
                    0 => stream_within(compatible(&url), within).await,
                    1 => {
                        let provider = AnthropicProvider::new("sk-test").with_base_url(url);
                        stream_within(provider, within).await
                    }
                    _ => {
                        let provider = GeminiProvider::new("g-test").with_base_url(url);
                        stream_within(provider, within).await
                    }
                }
            };
            let error = run(limit + 1).await.expect_err("one byte past the limit");
            assert!(
                matches!(error, AiError::StreamProtocol(PAST)),
                "{provider}: {error:?}"
            );
            // Exactly the limit passes the header check; the body then ends
            // short.
            let error = run(limit).await.expect_err("the body ends short");
            assert!(
                !matches!(error, AiError::StreamProtocol(PAST)),
                "{provider}: {error:?}"
            );
        }
    }
}
