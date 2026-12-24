//! Large texts are read away from the async worker, at every entry point,
//! with the verdicts of the synchronous check.
//!
//! Each test runs on a runtime with one thread. A call that reads its text on
//! that thread returns before any other task has run. One that leaves it can
//! do so too, when the other thread is done before the call first waits, so
//! those are tried again.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use async_trait::async_trait;
use futures_util::StreamExt;
use rullst_ai::ai::rag::{
    InMemoryRagAuditTrail, RagConfig, RagDocument, RagPipeline, RagRetrievalError, RagRetriever,
};
use rullst_ai::providers::{
    anthropic::AnthropicProvider,
    gemini::GeminiProvider,
    openai::OpenAiProvider,
    openai_compatible::{OpenAiCompatibleCapabilities, OpenAiCompatibleProvider},
};
use rullst_ai::{
    AdaptiveAiEvaluator, AiCancellation, AiClient, AiError, AiEvaluationDecision,
    AiEvaluationObservation, AiEvaluationStrategy, AiGuardrails, AiProvider, ChatMemoryConfig,
    ConversationId, FallbackProvider, InMemoryChatMemory, Message, StatefulChat, StreamingAiClient,
    StreamingAiProvider, StructuredOutputSchema,
};
use rullst_core::security::TenantContext;
use std::collections::BTreeSet;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

type Call<'a> = (String, Pin<Box<dyn Future<Output = ()> + 'a>>);

/// Whether another task ran before `call` returned.
async fn lets_others_run(call: impl Future<Output = ()>) -> bool {
    let ran = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&ran);
    tokio::spawn(async move { flag.store(true, Ordering::SeqCst) });
    call.await;
    ran.load(Ordering::SeqCst)
}

/// How often a call that leaves the worker is tried.
const TRIES: usize = 20;

/// Whether `call` lets another task run: in one of [`TRIES`] when it should.
async fn leaves<F: Future<Output = ()>>(expected: bool, call: impl Fn() -> F) -> bool {
    for _ in 0..if expected { TRIES } else { 1 } {
        if lets_others_run(call()).await {
            return true;
        }
    }
    false
}

/// The names of `calls` that let another task run.
async fn leaving(calls: Vec<Call<'_>>) -> BTreeSet<String> {
    let mut left = BTreeSet::new();
    for (name, call) in calls {
        if lets_others_run(call).await {
            left.insert(name);
        }
    }
    left
}

fn small() -> String {
    "word ".repeat(100)
}

fn large() -> String {
    "word ".repeat(1_000)
}

fn call<'a, T>(
    name: impl Into<String>,
    future: impl Future<Output = Result<T, AiError>> + 'a,
) -> Call<'a> {
    let name = name.into();
    let label = name.clone();
    (
        name,
        Box::pin(async move {
            if let Err(error) = future.await {
                assert!(
                    matches!(error, AiError::UnsupportedCapability { .. }),
                    "{label}: {error}"
                );
            }
        }),
    )
}

fn schema() -> StructuredOutputSchema {
    let object = serde_json::json!({
        "type": "object",
        "properties": {"ok": {"type": "boolean"}},
        "required": ["ok"],
        "additionalProperties": false
    });
    StructuredOutputSchema::new("answer", object).unwrap()
}

/// Returns the text it is given and overrides no optional method.
struct Echo;

#[async_trait]
impl AiProvider for Echo {
    async fn prompt(&self, text: &str) -> Result<String, AiError> {
        Ok(text.to_string())
    }

    async fn chat(&self, messages: &[Message]) -> Result<String, AiError> {
        let contents = messages.iter().map(|message| message.content.as_str());
        Ok(contents.collect::<Vec<_>>().join("\n"))
    }

    async fn embed(&self, _text: &str) -> Result<Vec<f32>, AiError> {
        Ok(vec![1.0])
    }
}

fn provider_calls<'a>(
    provider: &'a dyn AiProvider,
    text: &'a str,
    messages: &'a [Message],
    schema: &'a StructuredOutputSchema,
) -> Vec<Call<'a>> {
    let name = provider.provider_name();
    vec![
        call(format!("{name} prompt"), provider.prompt(text)),
        call(format!("{name} chat"), provider.chat(messages)),
        call(format!("{name} usage"), provider.chat_with_usage(messages)),
        call(format!("{name} embed"), provider.embed(text)),
        call(
            format!("{name} image"),
            provider.prompt_with_image(text, PNG),
        ),
        call(format!("{name} JSON"), provider.prompt_json(text)),
        call(
            format!("{name} schema"),
            provider.structured_output(text, schema),
        ),
    ]
}

#[tokio::test(flavor = "current_thread")]
async fn a_large_text_leaves_the_worker_in_every_provider_call() {
    let compatible = OpenAiCompatibleCapabilities::chat_only()
        .with_embeddings()
        .with_vision()
        .with_json_schema();
    let providers: Vec<Arc<dyn AiProvider>> = vec![
        Arc::new(OpenAiProvider::new("mock_key")),
        Arc::new(AnthropicProvider::new("mock_key")),
        Arc::new(GeminiProvider::new("mock_key")),
        Arc::new(OpenAiCompatibleProvider::deepseek("mock_key").unwrap()),
        Arc::new(
            OpenAiCompatibleProvider::mock("mock-model")
                .unwrap()
                .with_capabilities(compatible),
        ),
        Arc::new(FallbackProvider::new(vec![Arc::new(Echo)])),
    ];
    let schema = schema();
    let calls = |text: &'static str, messages: &'static [Message]| {
        let mut calls = providers
            .iter()
            .flat_map(|provider| provider_calls(provider.as_ref(), text, messages, &schema))
            .collect::<Vec<_>>();
        // The optional methods a custom provider inherits judge the text too.
        calls.push(call("image", Echo.prompt_with_image(text, PNG)));
        calls.push(call("JSON", Echo.prompt_json(text)));
        calls.push(call("schema", Echo.structured_output(text, &schema)));
        calls
    };
    let request = |text: String| -> (&'static str, &'static [Message]) {
        let text: &'static str = text.leak();
        (
            text,
            vec![Message::system("Be brief."), Message::user(text)].leak(),
        )
    };

    let (text, messages) = request(small());
    assert_eq!(leaving(calls(text, messages)).await, BTreeSet::new());

    let (text, messages) = request(large());
    let expected = calls(text, messages)
        .into_iter()
        .map(|(name, _)| name)
        .collect::<BTreeSet<_>>();
    let mut left = BTreeSet::new();
    for _ in 0..TRIES {
        left.extend(leaving(calls(text, messages)).await);
        if left == expected {
            break;
        }
    }
    assert_eq!(left, expected);
}

fn stream<'a>(
    name: &'a str,
    provider: impl StreamingAiProvider + 'a,
    messages: &'a [Message],
) -> Call<'a> {
    call(name, async move {
        let mut discard = |_: &str| -> Result<(), AiError> { Ok(()) };
        provider
            .stream_chat(
                messages,
                rullst_ai::StreamLimits::default(),
                &AiCancellation::new(),
                &mut discard,
            )
            .await
    })
}

fn prompt_stream<'a>(
    client: &'a StreamingAiClient<OpenAiCompatibleProvider>,
    text: &'a str,
) -> Call<'a> {
    call("stream prompt", async move {
        let mut discard = |_: &str| -> Result<(), AiError> { Ok(()) };
        let cancellation = AiCancellation::new();
        client
            .stream_prompt(text, &cancellation, &mut discard)
            .await
    })
}

fn chat_stream<'a>(
    client: &'a StreamingAiClient<OpenAiCompatibleProvider>,
    messages: &'a [Message],
) -> Call<'a> {
    call("stream chat", async move {
        let mut discard = |_: &str| -> Result<(), AiError> { Ok(()) };
        let cancellation = AiCancellation::new();
        client
            .stream_chat(messages, &cancellation, &mut discard)
            .await
    })
}

#[tokio::test(flavor = "current_thread")]
async fn a_large_text_leaves_the_worker_in_every_client_and_stream_call() {
    let client = AiClient::new(Echo);
    let streaming = StreamingAiClient::new(OpenAiCompatibleProvider::mock("mock").unwrap());
    for (text, is_large) in [(small(), false), (large(), true)] {
        let messages = [Message::user(text.as_str())];
        let calls = || {
            vec![
                call("prompt", client.prompt(&text)),
                call("image", client.prompt_with_image(&text, PNG)),
                call("embed", client.embed(&text)),
                call("chat", client.chat().user(text.as_str()).send()),
                call("usage", client.chat().user(text.as_str()).send_with_usage()),
                prompt_stream(&streaming, &text),
                chat_stream(&streaming, &messages),
                stream("Anthropic", AnthropicProvider::new("mock_key"), &messages),
                stream("Gemini", GeminiProvider::new("mock_key"), &messages),
            ]
        };
        let mut left = leaving(calls()).await;
        if is_large {
            for _ in 1..TRIES {
                if left.len() < calls().len() {
                    left.extend(leaving(calls()).await);
                }
            }
            assert_eq!(left.len(), calls().len(), "{left:?}");
        } else {
            assert_eq!(left, BTreeSet::new());
        }
    }
}

/// Answers every message with a large text.
struct LongReply;

#[async_trait]
impl AiProvider for LongReply {
    async fn prompt(&self, _text: &str) -> Result<String, AiError> {
        Ok(large())
    }

    async fn chat(&self, _messages: &[Message]) -> Result<String, AiError> {
        Ok(large())
    }

    async fn embed(&self, _text: &str) -> Result<Vec<f32>, AiError> {
        Ok(vec![1.0])
    }
}

#[tokio::test(flavor = "current_thread")]
async fn a_large_reply_of_a_stateful_chat_leaves_the_worker() {
    let tenant = TenantContext::try_new("tenant-1").unwrap();
    let conversation = ConversationId::try_new("one").unwrap();
    for (client, is_large) in [
        (AiClient::new(Echo), false),
        (AiClient::new(LongReply), true),
    ] {
        // A new conversation each time, so its history stays empty.
        let turn = || async {
            let memory = InMemoryChatMemory::new(ChatMemoryConfig::default());
            let chat = StatefulChat::new(client.clone(), memory);
            let created = chat.ensure_conversation(&tenant, &conversation).await;
            created.unwrap();
            chat.send(&tenant, &conversation, "hello").await.unwrap();
        };
        assert_eq!(leaves(is_large, turn).await, is_large);
    }
}

struct Retriever(usize);

#[async_trait]
impl RagRetriever for Retriever {
    async fn retrieve(
        &self,
        tenant: &TenantContext,
        _embedding: &[f32],
        _limit: usize,
    ) -> Result<Vec<RagDocument>, RagRetrievalError> {
        let content = "word ".repeat(self.0);
        Ok(vec![
            RagDocument::try_new(tenant, "one", content.as_str(), 1.0).unwrap(),
            RagDocument::try_new(tenant, "two", content.as_str(), 0.5).unwrap(),
        ])
    }
}

/// The documents are masked whole, so they count although the prompt built
/// from 40 characters of them is small.
#[tokio::test(flavor = "current_thread")]
async fn large_retrieved_documents_leave_the_worker() {
    let tenant = TenantContext::try_new("tenant-1").unwrap();
    for (words, is_large) in [(20, false), (300, true)] {
        let audit = InMemoryRagAuditTrail::new(TRIES).unwrap();
        let pipeline = RagPipeline::new(AiClient::new(Echo), Retriever(words), audit)
            .with_config(RagConfig::try_new(2, 20, 40).unwrap());
        let answer = || async {
            let answer = pipeline.answer(&tenant, "Which words?").await.unwrap();
            assert_eq!(answer.sources().len(), 2);
            assert!(answer.sources().iter().all(|source| source.truncated()));
        };
        assert_eq!(leaves(is_large, answer).await, is_large, "{words}");
    }
}

struct OnePrompt(String);

impl AiEvaluationStrategy for OnePrompt {
    fn initial_prompt(&mut self) -> String {
        self.0.clone()
    }

    fn observe(&mut self, _observation: &AiEvaluationObservation<'_>) -> AiEvaluationDecision {
        AiEvaluationDecision::pass("done")
    }
}

#[tokio::test(flavor = "current_thread")]
async fn a_large_evaluation_prompt_leaves_the_worker() {
    let evaluator = AdaptiveAiEvaluator::new(Echo);
    for (text, is_large) in [(small(), false), (large(), true)] {
        let run = || async {
            let cancellation = AiCancellation::new();
            let mut strategy = OnePrompt(text.clone());
            evaluator
                .run("suite", "subject", &mut strategy, &cancellation)
                .await
                .unwrap();
        };
        assert_eq!(leaves(is_large, run).await, is_large);
    }
}

/// How much more than one reading per CPU a program below asks for.
fn many() -> usize {
    8 * std::thread::available_parallelism().map_or(1, std::num::NonZero::get)
}

/// A document import: embeddings some at a time, and for each result a
/// summary, while nothing polls the other embeddings.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_import_that_awaits_a_prompt_between_embeddings_finishes() {
    let client = AiClient::new(Echo);
    let import = async {
        let embeddings = (0..4 * many()).map(|_| {
            let client = client.clone();
            async move { client.embed(&large()).await }
        });
        let mut results = futures_util::stream::iter(embeddings).buffer_unordered(many());
        let mut done = 0;
        while let Some(result) = results.next().await {
            result.unwrap();
            client.prompt(&large()).await.unwrap();
            done += 1;
        }
        done
    };
    let done = tokio::time::timeout(Duration::from_secs(60), import).await;
    assert_eq!(done, Ok(4 * many()));
}

/// A branch of `select!` that prompts while the other branch, already
/// polled, waits for prompts of its own.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_select_branch_that_prompts_while_other_prompts_wait_finishes() {
    let client = AiClient::new(Echo);
    let text = large();
    let program = async {
        let prompts = (0..many()).map(|_| client.prompt(&text));
        let mut prompts = std::pin::pin!(futures_util::future::join_all(prompts));
        loop {
            tokio::select! {
                biased;
                answers = &mut prompts => break answers.len(),
                () = tokio::task::yield_now() => {
                    client.prompt(&text).await.unwrap();
                }
            }
        }
    };
    let answers = tokio::time::timeout(Duration::from_secs(60), program).await;
    assert_eq!(answers, Ok(many()));
}

/// Every case of the packaged corpus, as it is and inside a large text, gets
/// from the client the answer of the synchronous check.
#[tokio::test(flavor = "current_thread")]
async fn the_corpus_gets_the_same_verdicts_at_every_size() {
    let corpus: serde_json::Value =
        serde_json::from_str(include_str!("../evals/guardrails-v1.json")).unwrap();
    let client = AiClient::new(Echo);
    let cases = corpus["cases"].as_array().unwrap();
    assert!(cases.len() > 10);
    let mut refused = 0;
    for case in cases {
        let input = case["input"].as_str().unwrap();
        for text in [
            input.to_string(),
            format!("{}\n\n{input}", large()),
            format!("{input}\n\n{}", large()),
            format!("{input}\n\n{}", "word ".repeat(20_000)),
        ] {
            let expected = AiGuardrails::prepare(&text).map_err(|error| error.to_string());
            let answer = client
                .prompt(&text)
                .await
                .map_err(|error| error.to_string());
            assert_eq!(answer, expected, "{}: {} bytes", case["id"], text.len());
            let chat = client.chat().user(text.as_str()).send().await;
            assert_eq!(chat.map_err(|error| error.to_string()), expected);
            refused += usize::from(expected.is_err());
        }
    }
    assert!(refused > 10, "{refused}");
}
