//! Long streamed replies against scripted loopback servers: their time bounds
//! and their chunk count.
//!
//! The fixtures run on their own threads with real sleeps, and every bound
//! under test is at least five times the pause it must tolerate or at most a
//! fifth of the wait that would wrongly pass it. A paused Tokio clock is not
//! used: it advances whenever the runtime finds no ready I/O, so virtual time
//! would outrun the delivery of loopback bytes and fire idle bounds early.

use super::{
    anthropic::AnthropicProvider,
    gemini::GeminiProvider,
    openai_compatible::{OpenAiCompatibleCapabilities, OpenAiCompatibleProvider},
};
use crate::ai::{AiCancellation, AiError, Message, StreamingAiClient, StreamingAiProvider};
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    thread,
    time::{Duration, Instant},
};

/// One step of a scripted response.
#[derive(Clone, Copy)]
enum Step {
    Write(&'static str),
    Pause(Duration),
}

const SSE_HEAD: &str =
    "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n";

/// Reads one request (headers and declared body) from `stream`.
fn read_request(stream: &mut TcpStream) {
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
            return;
        }
    }
}

/// Serves one connection: reads the request, then runs `steps` and closes.
/// A write the client no longer reads ends the script.
fn serve(steps: Vec<Step>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("fixture binds");
    let address = listener.local_addr().expect("fixture address");
    thread::spawn(move || {
        let Ok((mut stream, _)) = listener.accept() else {
            return;
        };
        let _ = stream.set_nodelay(true);
        read_request(&mut stream);
        for step in steps {
            match step {
                Step::Write(bytes) => {
                    if stream.write_all(bytes.as_bytes()).is_err() {
                        return;
                    }
                }
                Step::Pause(duration) => thread::sleep(duration),
            }
        }
    });
    format!("http://{address}")
}

/// The SSE head, `first`, then `repeats` pauses each followed by `event`,
/// then `last`.
fn drip(first: &'static str, event: &'static str, gap: Duration, repeats: usize) -> Vec<Step> {
    let mut steps = vec![Step::Write(SSE_HEAD), Step::Write(first)];
    for _ in 0..repeats {
        steps.push(Step::Pause(gap));
        steps.push(Step::Write(event));
    }
    steps
}

/// The wire events of one provider: an opening event with text `x`, a text
/// event `x` and the events that end a complete reply.
struct Protocol {
    open: &'static str,
    text: &'static str,
    finish: &'static str,
}

const ANTHROPIC: Protocol = Protocol {
    open: "event: message_start\ndata: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":1}}}\n\ndata: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"x\"}}\n\n",
    text: "data: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"x\"}}\n\n",
    finish: "data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"}}\n\ndata: {\"type\":\"message_stop\"}\n\n",
};

const GEMINI: Protocol = Protocol {
    open: "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"x\"}]}}]}\n\n",
    text: "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"x\"}]}}]}\n\n",
    finish: "data: {\"candidates\":[{\"content\":{\"parts\":[]},\"finishReason\":\"STOP\"}]}\n\n",
};

const COMPATIBLE: Protocol = Protocol {
    open: "data: {\"choices\":[{\"delta\":{\"role\":\"assistant\",\"content\":\"x\"}}]}\n\n",
    text: "data: {\"choices\":[{\"delta\":{\"content\":\"x\"}}]}\n\n",
    finish: "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n",
};

/// The timeout builders every streaming provider has.
trait Timeouts: StreamingAiProvider + Sized {
    fn request(self, timeout: Duration) -> Self;
    fn idle(self, timeout: Duration) -> Self;
    fn total(self, timeout: Duration) -> Self;
}

macro_rules! timeouts {
    ($provider:ty) => {
        impl Timeouts for $provider {
            fn request(self, timeout: Duration) -> Self {
                self.with_request_timeout(timeout)
            }
            fn idle(self, timeout: Duration) -> Self {
                self.with_stream_idle_timeout(timeout)
            }
            fn total(self, timeout: Duration) -> Self {
                self.with_stream_total_timeout(timeout)
            }
        }
    };
}
timeouts!(AnthropicProvider);
timeouts!(GeminiProvider);
timeouts!(OpenAiCompatibleProvider);

fn anthropic(url: &str) -> AnthropicProvider {
    AnthropicProvider::new("sk-test").with_base_url(url)
}

fn gemini(url: &str) -> GeminiProvider {
    GeminiProvider::new("g-test").with_base_url(url)
}

fn compatible(url: &str) -> OpenAiCompatibleProvider {
    OpenAiCompatibleProvider::try_local(format!("{url}/v1"), "local")
        .expect("loopback provider")
        .with_capabilities(OpenAiCompatibleCapabilities::chat_only().with_streaming())
}

/// Streams one prompt; returns the delivered text, the result and the time
/// it took.
async fn stream<P: StreamingAiProvider>(provider: P) -> (String, Result<(), AiError>, Duration) {
    let client = StreamingAiClient::new(provider);
    let mut text = String::new();
    let mut sink = |chunk: &str| {
        text.push_str(chunk);
        Ok(())
    };
    let started = Instant::now();
    let result = tokio::time::timeout(
        Duration::from_secs(20),
        client.stream_chat(&[Message::user("hi")], &AiCancellation::new(), &mut sink),
    )
    .await
    .expect("every stream bound ends the call");
    (text, result.map(|_| ()), started.elapsed())
}

/// Asserts a timeout transport error with exactly `expected` as its text.
fn assert_timeout(result: Result<(), AiError>, expected: &str) {
    match result {
        Err(AiError::RequestError(error)) => {
            assert!(error.is_timeout(), "{error}");
            assert!(!error.is_connect(), "{error}");
            assert!(std::error::Error::source(&error).is_none(), "{error}");
            assert_eq!(error.to_string(), expected);
        }
        other => panic!("expected a timeout, got {other:?}"),
    }
}

const MILLIS_300: Duration = Duration::from_millis(300);
const ONE_SECOND: Duration = Duration::from_secs(1);
/// Longer than any bound under test and shorter than every default, so an
/// assertion `elapsed < WELL_BEFORE` shows which bound ended the stream.
const WELL_BEFORE: Duration = Duration::from_secs(5);
const HOLD: Duration = Duration::from_secs(10);

/// A stream that keeps sending for longer than the request timeout, with
/// pauses a fifth of it, completes.
async fn outlives_the_request_timeout<P: Timeouts>(protocol: &Protocol, build: fn(&str) -> P) {
    let mut steps = drip(protocol.open, protocol.text, Duration::from_millis(200), 8);
    steps.push(Step::Write(protocol.finish));
    let url = serve(steps);
    let (text, result, elapsed) = stream(build(&url).request(ONE_SECOND)).await;
    result.expect("a stream that keeps sending completes");
    assert_eq!(text, "x".repeat(9));
    assert!(elapsed > ONE_SECOND, "{elapsed:?}");
}

/// Headers and then nothing fail at the idle timeout, long before the
/// request timeout (30 seconds) and the server's hold.
async fn silence_fails_at_the_idle_timeout<P: Timeouts>(build: fn(&str) -> P) {
    let url = serve(vec![Step::Write(SSE_HEAD), Step::Pause(HOLD)]);
    let (text, result, elapsed) = stream(build(&url).idle(MILLIS_300)).await;
    assert_timeout(
        result,
        "no stream data within the stream idle timeout of 300ms",
    );
    assert_eq!(text, "");
    assert!(
        elapsed >= MILLIS_300 && elapsed < WELL_BEFORE,
        "{elapsed:?}"
    );
}

/// Text every 100 ms for four seconds stays within the idle timeout and
/// fails at the one-second total timeout, after part of the reply arrived.
async fn slow_drip_fails_at_the_total_timeout<P: Timeouts>(
    protocol: &Protocol,
    build: fn(&str) -> P,
) {
    let url = serve(drip(
        protocol.open,
        protocol.text,
        Duration::from_millis(100),
        40,
    ));
    let (text, result, elapsed) = stream(build(&url).total(ONE_SECOND)).await;
    assert_timeout(
        result,
        "the stream did not end within the stream total timeout of 1s",
    );
    assert!(!text.is_empty() && text.len() < 41, "{text}");
    assert!(
        elapsed >= ONE_SECOND && elapsed < WELL_BEFORE,
        "{elapsed:?}"
    );
}

/// A server that reads the request and never answers fails at the request
/// timeout.
async fn missing_headers_fail_at_the_request_timeout<P: Timeouts>(build: fn(&str) -> P) {
    let url = serve(vec![Step::Pause(HOLD)]);
    let (_, result, elapsed) = stream(build(&url).request(MILLIS_300)).await;
    assert_timeout(
        result,
        "no response headers within the request timeout of 300ms",
    );
    assert!(
        elapsed >= MILLIS_300 && elapsed < WELL_BEFORE,
        "{elapsed:?}"
    );
}

macro_rules! provider_cases {
    ($name:ident, $protocol:expr, $build:expr) => {
        mod $name {
            use super::*;

            #[tokio::test]
            async fn a_stream_may_outlive_the_request_timeout() {
                outlives_the_request_timeout(&$protocol, $build).await;
            }

            #[tokio::test]
            async fn silence_after_the_headers_fails_at_the_idle_timeout() {
                silence_fails_at_the_idle_timeout($build).await;
            }

            #[tokio::test]
            async fn a_slow_drip_fails_at_the_total_timeout() {
                slow_drip_fails_at_the_total_timeout(&$protocol, $build).await;
            }

            #[tokio::test]
            async fn missing_headers_fail_at_the_request_timeout() {
                super::missing_headers_fail_at_the_request_timeout($build).await;
            }
        }
    };
}

provider_cases!(anthropic_stream, ANTHROPIC, anthropic);
provider_cases!(gemini_stream, GEMINI, gemini);
provider_cases!(compatible_stream, COMPATIBLE, compatible);

#[tokio::test]
async fn the_idle_timeout_defaults_to_the_request_timeout() {
    let url = serve(vec![
        Step::Write(SSE_HEAD),
        Step::Write(COMPATIBLE.open),
        Step::Pause(HOLD),
    ]);
    let (text, result, elapsed) = stream(compatible(&url).request(MILLIS_300)).await;
    assert_timeout(
        result,
        "no stream data within the stream idle timeout of 300ms",
    );
    assert_eq!(text, "x", "the text sent before the stall reached the sink");
    assert!(
        elapsed >= MILLIS_300 && elapsed < WELL_BEFORE,
        "{elapsed:?}"
    );
}

#[tokio::test]
async fn an_error_body_that_stalls_keeps_the_status() {
    let url = serve(vec![
        Step::Write(
            "HTTP/1.1 503 Service Unavailable\r\nContent-Type: application/json\r\nContent-Length: 64\r\n\r\n{",
        ),
        Step::Pause(HOLD),
    ]);
    let (_, result, elapsed) = stream(anthropic(&url).idle(MILLIS_300)).await;
    match result {
        Err(AiError::HttpStatus(error)) => {
            assert_eq!((error.status(), error.message()), (503, None));
        }
        other => panic!("expected the 503 status, got {other:?}"),
    }
    assert!(
        elapsed >= MILLIS_300 && elapsed < WELL_BEFORE,
        "{elapsed:?}"
    );
}

/// A server that sends one character per event (OpenAI-compatible servers
/// send about one token per event) streams a reply of 5,000 chunks.
#[tokio::test]
async fn a_reply_of_five_thousand_one_character_events_completes() {
    let mut steps = drip(COMPATIBLE.open, COMPATIBLE.text, Duration::ZERO, 4_999);
    steps.push(Step::Write(COMPATIBLE.finish));
    let url = serve(steps);
    let (text, result, _) = stream(compatible(&url)).await;
    result.expect("a reply of 5,000 chunks completes");
    assert_eq!(text, "x".repeat(5_000));
}
