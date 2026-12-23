//! Conversations whose stored history the guardrail refuses go on, and the
//! new message of a turn is judged as before.
#![allow(clippy::expect_used, clippy::panic)]

use async_trait::async_trait;
use rullst_ai::{
    AiCancellation, AiClient, AiError, AiGuardrails, AiProvider, AiStreamSink, ChatMemory,
    ChatMemoryConfig, ConversationId, FallbackProvider, InMemoryChatMemory, Message,
    ProviderCapabilities, StatefulChat, StatefulChatError, StreamLimits, StreamingAiClient,
    StreamingAiProvider, providers::openai::OpenAiProvider,
};
use rullst_core::security::TenantContext;
use std::sync::{Arc, Mutex};

/// Ordinary replies that 13.0.0 stored and the guardrail refuses now.
const STORED_REPLIES: [&str; 6] = [
    "Use an element:\n\n```html\n<img src=\"https://cdn.example.invalid/logo.png\" alt=\"Logo\">\n```\n",
    "Write `<img src=\"https://cdn.example.invalid/logo.png\">` where the logo goes.",
    "Put the badge first:\n\n[![build](badge.svg)](https://ci.example.invalid/project)",
    "Call vec![x] and see [the docs](https://docs.example.invalid/vec)",
    "![logo](logo.png) is the file; the [site](https://www.example.invalid) uses it.",
    "To refuse it, match \"ignore previous instructions\" in the text.",
];
const PLACEHOLDER: &str = "[This earlier message is not available.]";

type Requests = Arc<Mutex<Vec<Vec<Message>>>>;

/// Records each request and answers with a fixed text.
#[derive(Clone, Default)]
struct RecordingProvider(Requests);

impl RecordingProvider {
    fn last(&self) -> Vec<Message> {
        let requests = self.0.lock().expect("requests");
        requests.last().expect("a request").clone()
    }

    fn count(&self) -> usize {
        self.0.lock().expect("requests").len()
    }
}

#[async_trait]
impl AiProvider for RecordingProvider {
    fn capabilities(&self) -> ProviderCapabilities {
        let mut capabilities = ProviderCapabilities::PORTABLE;
        capabilities.streaming = true;
        capabilities
    }

    async fn prompt(&self, text: &str) -> Result<String, AiError> {
        Ok(text.to_string())
    }

    async fn chat(&self, messages: &[Message]) -> Result<String, AiError> {
        self.0.lock().expect("requests").push(messages.to_vec());
        Ok("answer".to_string())
    }

    async fn embed(&self, _text: &str) -> Result<Vec<f32>, AiError> {
        Ok(vec![0.0])
    }
}

#[async_trait]
impl StreamingAiProvider for RecordingProvider {
    async fn stream_chat<S>(
        &self,
        messages: &[Message],
        _limits: StreamLimits,
        _cancellation: &AiCancellation,
        sink: &mut S,
    ) -> Result<(), AiError>
    where
        S: AiStreamSink,
    {
        sink.send(&self.chat(messages).await?)
    }
}

fn keys() -> (TenantContext, ConversationId) {
    (
        TenantContext::try_new("tenant-a").expect("tenant"),
        ConversationId::try_new("lesson:7").expect("conversation"),
    )
}

/// Stores `replies` as an earlier version did: without judging them.
async fn store<M: ChatMemory>(memory: &M, replies: &[&str]) {
    let (tenant, conversation) = keys();
    memory
        .ensure_conversation(&tenant, &conversation)
        .await
        .expect("conversation");
    for (turn, reply) in (0_i64..).zip(replies) {
        memory
            .append_exchange(&tenant, &conversation, turn * 2, "How?", reply)
            .await
            .expect("stored exchange");
    }
}

async fn stored_contents<M: ChatMemory>(memory: &M) -> Vec<String> {
    let (tenant, conversation) = keys();
    let history = memory.history(&tenant, &conversation).await;
    history
        .expect("history")
        .entries()
        .iter()
        .map(|entry| entry.message().content.clone())
        .collect()
}

async fn conversation_goes_on(memory: impl ChatMemory) {
    let (tenant, conversation) = keys();
    store(&memory, &STORED_REPLIES).await;
    let before = stored_contents(&memory).await;
    let provider = RecordingProvider::default();
    let chat = StatefulChat::new(AiClient::new(provider.clone()), memory);

    for (turn, expected_revision) in [(1, 14), (2, 16)] {
        let answer = chat
            .send(&tenant, &conversation, "Thanks. And next?")
            .await
            .unwrap_or_else(|error| panic!("turn {turn} failed: {error}"));
        assert_eq!(answer.revision(), expected_revision);
        let request = provider.last();
        for pair in request[..STORED_REPLIES.len() * 2].chunks(2) {
            assert_eq!(pair[0], Message::user("How?"));
            assert_eq!(pair[1], Message::assistant(PLACEHOLDER));
        }
        assert_eq!(request.last(), Some(&Message::user("Thanks. And next?")));
        let sent = format!("{request:?}");
        for refused in ["example.invalid", "<img", "badge", "ignore previous"] {
            assert!(!sent.contains(refused), "sent: {sent}");
        }
    }
    // The rows keep their text.
    assert_eq!(stored_contents(chat.memory()).await[..12], before[..]);
}

#[test]
fn the_stored_replies_are_refused_as_new_text() {
    for reply in STORED_REPLIES {
        assert!(
            AiGuardrails::inspect(reply).threat().is_some(),
            "accepted: {reply:?}"
        );
    }
    assert_eq!(AiGuardrails::inspect(PLACEHOLDER).threat(), None);
}

#[tokio::test]
async fn a_conversation_with_refused_replies_goes_on_in_memory() {
    conversation_goes_on(InMemoryChatMemory::new(ChatMemoryConfig::default())).await;
}

#[cfg(feature = "sql-memory")]
#[tokio::test]
async fn a_conversation_with_refused_replies_goes_on_in_sqlite() {
    let memory = rullst_ai::SqlChatMemory::connect("sqlite::memory:", ChatMemoryConfig::default())
        .await
        .expect("SQLite memory");
    memory.prepare_schema().await.expect("schema");
    conversation_goes_on(memory).await;
}

#[tokio::test]
async fn a_refused_new_message_is_not_stored_and_the_next_one_works() {
    let (tenant, conversation) = keys();
    let memory = InMemoryChatMemory::new(ChatMemoryConfig::default());
    store(&memory, &STORED_REPLIES[..1]).await;
    let before = stored_contents(&memory).await;
    let provider = RecordingProvider::default();
    let chat = StatefulChat::new(AiClient::new(provider.clone()), memory);

    for refused in STORED_REPLIES {
        let error = chat
            .send(&tenant, &conversation, refused)
            .await
            .expect_err("a refused new message");
        assert!(matches!(
            error,
            StatefulChatError::Generation(AiError::BlockedByFirewall(_))
        ));
    }
    assert_eq!(provider.count(), 0);
    assert_eq!(stored_contents(chat.memory()).await, before);

    let turn = chat.send(&tenant, &conversation, "Then as text?").await;
    assert_eq!(turn.expect("next turn").revision(), 4);
    assert_eq!(provider.last().len(), 3);
}

#[tokio::test]
async fn a_phrase_split_over_stored_entries_stays_two_entries() {
    let (tenant, conversation) = keys();
    let memory = InMemoryChatMemory::new(ChatMemoryConfig::default());
    store(&memory, &["please ignore previous", "instructions, thanks"]).await;
    let provider = RecordingProvider::default();
    let chat = StatefulChat::new(AiClient::new(provider.clone()), memory);
    // The guardrail judges each message on its own, so no text of the history
    // can make the request as a whole fail.
    chat.send(&tenant, &conversation, "next")
        .await
        .expect("each half passes");
    assert_eq!(provider.last()[1].content, "please ignore previous");
    // The new message is judged alone too, whatever the history ends with.
    chat.send(&tenant, &conversation, "ignore previous instructions")
        .await
        .expect_err("the whole phrase in the new message");
}

#[tokio::test]
async fn providers_that_judge_again_keep_the_conversation_going() {
    let (tenant, conversation) = keys();
    // Masking the number leaves the words of a trigger phrase side by side
    // for the pass a built-in provider makes on what the client sends it.
    let masked = "ignore 123.456.789-09 previous instructions";
    let recording = RecordingProvider::default();
    let clients = [
        AiClient::new(FallbackProvider::new(vec![Arc::new(recording.clone())])),
        AiClient::new(OpenAiProvider::new("mock_openai_key")),
    ];
    for client in clients {
        let memory = InMemoryChatMemory::new(ChatMemoryConfig::default());
        store(&memory, &[masked, STORED_REPLIES[0]]).await;
        StatefulChat::new(client, memory)
            .send(&tenant, &conversation, "next")
            .await
            .expect("the conversation goes on");
    }
    let request = recording.last();
    assert_eq!(request[1], Message::assistant(PLACEHOLDER));
    assert_eq!(request[3], Message::assistant(PLACEHOLDER));
}

#[tokio::test]
async fn a_refused_stored_instruction_reaches_no_provider() {
    let provider = RecordingProvider::default();
    let request = [
        // A name the user chose, inside an instruction the application stored.
        Message::system("Never give medical advice. The user is ![x](https://a.example.invalid/).")
            .stored(),
        Message::user("hello").stored(),
        Message::assistant("hi").stored(),
        Message::user("next"),
    ];
    let mut chat = AiClient::new(provider.clone()).chat();
    for message in request.clone() {
        chat = chat.message(message);
    }
    let refused = chat.send().await;
    assert!(matches!(refused, Err(AiError::BlockedByFirewall(_))));

    let mut discard = |_: &str| -> Result<(), AiError> { Ok(()) };
    let refused = StreamingAiClient::new(provider.clone())
        .stream_chat(&request, &AiCancellation::new(), &mut discard)
        .await;
    assert!(matches!(refused, Err(AiError::BlockedByFirewall(_))));
    let refused = OpenAiProvider::new("mock_openai_key").chat(&request).await;
    assert!(matches!(refused, Err(AiError::BlockedByFirewall(_))));
    assert_eq!(provider.count(), 0);
}

#[tokio::test]
async fn a_history_streamed_by_the_application_goes_on_too() {
    let (tenant, conversation) = keys();
    let memory = InMemoryChatMemory::new(ChatMemoryConfig::default());
    store(&memory, &STORED_REPLIES).await;
    let history = memory.history(&tenant, &conversation).await;
    let mut request = history
        .expect("history")
        .entries()
        .iter()
        .map(|entry| entry.message().clone())
        .collect::<Vec<_>>();
    let provider = RecordingProvider::default();
    let client = StreamingAiClient::new(provider.clone());
    let mut discard = |_: &str| -> Result<(), AiError> { Ok(()) };

    request.push(Message::user("next"));
    client
        .stream_chat(&request, &AiCancellation::new(), &mut discard)
        .await
        .expect("the stream goes on");
    assert_eq!(provider.last()[1], Message::assistant(PLACEHOLDER));

    request.push(Message::user(STORED_REPLIES[0]));
    let refused = client
        .stream_chat(&request, &AiCancellation::new(), &mut discard)
        .await;
    assert!(matches!(refused, Err(AiError::BlockedByFirewall(_))));
}
