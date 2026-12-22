use super::*;
use crate::ai::guardrails::MAX_READ_BYTES;
use crate::ai::rag::{InMemoryRagAuditTrail, RagAuditError, RagAuditFuture, RagAuditSink};
use crate::ai::{AiProvider, Message};
use std::sync::{Arc, Mutex};

/// Records how many generation requests reached the provider.
struct CountingProvider {
    prompts: Arc<Mutex<usize>>,
}

#[async_trait]
impl AiProvider for CountingProvider {
    async fn prompt(&self, _text: &str) -> Result<String, AiError> {
        *self.prompts.lock().expect("prompt count") += 1;
        Ok("grounded answer".to_string())
    }

    async fn chat(&self, _messages: &[Message]) -> Result<String, AiError> {
        Ok("unused".to_string())
    }

    async fn embed(&self, _text: &str) -> Result<Vec<f32>, AiError> {
        Ok(vec![1.0, 0.0])
    }
}

struct FixtureRetriever {
    documents: Vec<RagDocument>,
}

#[async_trait]
impl RagRetriever for FixtureRetriever {
    async fn retrieve(
        &self,
        _tenant: &TenantContext,
        _query_embedding: &[f32],
        _limit: usize,
    ) -> Result<Vec<RagDocument>, RagRetrievalError> {
        Ok(self.documents.clone())
    }
}

async fn answer_with(contexts: [&str; 2]) -> (Result<RagAnswer, RagError>, RagAuditOutcome, usize) {
    let tenant = TenantContext::try_new("tenant:docs").expect("tenant");
    let documents = contexts
        .iter()
        .enumerate()
        .map(|(index, content)| {
            RagDocument::try_new(&tenant, format!("doc-{index}"), *content, 1.0).expect("doc")
        })
        .collect();
    let prompts = Arc::new(Mutex::new(0));
    let audit = Arc::new(InMemoryRagAuditTrail::new(4).expect("audit"));
    let pipeline = RagPipeline::new(
        AiClient::new(CountingProvider {
            prompts: Arc::clone(&prompts),
        }),
        FixtureRetriever { documents },
        Arc::clone(&audit),
    );
    let result = pipeline.answer(&tenant, "How do I add a logo?").await;
    let outcome = audit.entries().expect("audit")[0].event.outcome;
    let prompts = *prompts.lock().expect("prompt count");
    (result, outcome, prompts)
}

#[tokio::test]
async fn separately_safe_documents_are_judged_together_without_false_beacons() {
    // A relative image in one document and a link in another are not a beacon.
    let (result, outcome, prompts) = answer_with([
        "![logo](assets/logo.png) sits in the header.",
        "See https://docs.rs for details.",
    ])
    .await;
    assert_eq!(result.expect("answer").answer(), "grounded answer");
    assert_eq!(outcome, RagAuditOutcome::Succeeded);
    assert_eq!(prompts, 1);

    // An undefined reference is literal text next to an unrelated link.
    let (result, _, _) = answer_with([
        "The logo is ![logo][site-logo] in the header.",
        "See https://docs.rs for details.",
    ])
    .await;
    assert_eq!(result.expect("answer").answer(), "grounded answer");

    // A combination the guardrail still blocks is context, not generation:
    // each passage is safe alone, but together they define a remote image.
    let (result, outcome, prompts) = answer_with([
        "The logo is ![logo][site-logo] in the header.",
        "[site-logo]: https://example.invalid/logo.png",
    ])
    .await;
    assert!(matches!(
        result,
        Err(RagError::Generation(AiError::BlockedByFirewall(code))) if code == "data_exfiltration"
    ));
    assert_eq!(outcome, RagAuditOutcome::ContextRejected);
    assert_eq!(prompts, 0);
}

#[tokio::test]
async fn a_foreign_document_after_the_exhausted_budget_is_still_rejected() {
    let tenant = TenantContext::try_new("tenant:docs").expect("tenant");
    let foreign = TenantContext::try_new("tenant:other").expect("foreign tenant");
    // The first passage alone exhausts the five-character context budget, so
    // the loop used to stop at the next document before reaching doc-2.
    let documents = vec![
        RagDocument::try_new(&tenant, "doc-0", "first passage", 1.0).expect("doc"),
        RagDocument::try_new(&tenant, "doc-1", "second passage", 0.8).expect("doc"),
        RagDocument::try_new(&foreign, "doc-2", "foreign passage", 0.5).expect("doc"),
    ];
    let prompts = Arc::new(Mutex::new(0));
    let audit = Arc::new(InMemoryRagAuditTrail::new(4).expect("audit"));
    let pipeline = RagPipeline::new(
        AiClient::new(CountingProvider {
            prompts: Arc::clone(&prompts),
        }),
        FixtureRetriever { documents },
        Arc::clone(&audit),
    )
    .with_config(RagConfig::try_new(3, 64, 5).expect("config"));
    let result = pipeline.answer(&tenant, "How do I add a logo?").await;
    assert!(
        matches!(&result, Err(RagError::InvalidDocument(message)) if message.contains("doc-2")),
        "unexpected result: {result:?}"
    );
    assert_eq!(
        audit.entries().expect("audit")[0].event.outcome,
        RagAuditOutcome::ContextRejected
    );
    assert_eq!(*prompts.lock().expect("prompt count"), 0);
}

#[test]
fn document_and_question_bounds_accept_their_exact_ceilings() {
    let tenant = TenantContext::try_new("tenant:docs").expect("tenant");
    assert!(RagDocument::try_new(&tenant, "d".repeat(256), "content", 0.0).is_ok());
    assert!(RagDocument::try_new(&tenant, "d".repeat(257), "content", 0.0).is_err());
    assert!(RagDocument::try_new(&tenant, "doc", "c".repeat(65_536), 0.0).is_ok());
    assert!(RagDocument::try_new(&tenant, "doc", "c".repeat(65_537), 0.0).is_err());
    let document = RagDocument::try_new(&tenant, "doc", "content", 0.25).expect("doc");
    assert_eq!(document.score().to_bits(), 0.25_f32.to_bits());

    assert!(validate_question(&"q".repeat(8_192)).is_ok());
    assert!(validate_question(&"q".repeat(8_193)).is_err());
}

/// Answers every prompt with the same text.
struct FixedAnswer(String);

#[async_trait]
impl AiProvider for FixedAnswer {
    async fn prompt(&self, _text: &str) -> Result<String, AiError> {
        Ok(self.0.clone())
    }

    async fn chat(&self, _messages: &[Message]) -> Result<String, AiError> {
        Ok("unused".to_string())
    }

    async fn embed(&self, _text: &str) -> Result<Vec<f32>, AiError> {
        Ok(vec![1.0, 0.0])
    }
}

#[tokio::test]
async fn a_whole_document_is_not_truncated_and_a_64_kib_answer_is_kept() {
    let tenant = TenantContext::try_new("tenant:docs").expect("tenant");
    let documents = vec![RagDocument::try_new(&tenant, "doc-0", "abcdefgh", 1.0).expect("doc")];
    let audit = Arc::new(InMemoryRagAuditTrail::new(4).expect("audit"));
    let long_answer = "a".repeat(65_536);
    let pipeline = RagPipeline::new(
        AiClient::new(FixedAnswer(long_answer.clone())),
        FixtureRetriever { documents },
        Arc::clone(&audit),
    )
    .with_config(RagConfig::try_new(2, 16, 32).expect("config"));

    let result = pipeline
        .answer(&tenant, "How do I add a logo?")
        .await
        .expect("a 64 KiB answer is within the bound");
    assert_eq!(result.answer(), long_answer);
    assert_eq!(result.sources()[0].included_chars(), 8);
    assert!(!result.sources()[0].truncated());
    // The audit counts the 8 characters used, not the 32-character budget.
    let entries = audit.entries().expect("audit");
    assert_eq!(entries[0].event.context_chars, 8);
    assert_eq!(entries[0].event.outcome, RagAuditOutcome::Succeeded);
}

/// Refuses synchronous records and counts the ones made through
/// `record_async`.
struct AsyncOnlySink {
    recorded: Mutex<usize>,
}

impl RagAuditSink for AsyncOnlySink {
    fn record(&self, _event: RagAuditEvent) -> Result<(), RagAuditError> {
        Err(RagAuditError::new("synchronous record"))
    }

    fn record_async(&self, _event: RagAuditEvent) -> RagAuditFuture<'_> {
        Box::pin(async move {
            *self.recorded.lock().expect("record count") += 1;
            Ok(())
        })
    }
}

#[tokio::test]
async fn answers_record_through_record_async_also_behind_an_arc() {
    let tenant = TenantContext::try_new("tenant:docs").expect("tenant");
    let document =
        RagDocument::try_new(&tenant, "doc-0", "The logo sits in the header.", 1.0).expect("doc");
    let sink = Arc::new(AsyncOnlySink {
        recorded: Mutex::new(0),
    });
    let pipeline = RagPipeline::new(
        AiClient::new(CountingProvider {
            prompts: Arc::new(Mutex::new(0)),
        }),
        FixtureRetriever {
            documents: vec![document],
        },
        Arc::clone(&sink),
    );
    pipeline
        .answer(&tenant, "How do I add a logo?")
        .await
        .expect("answer");
    assert!(matches!(
        pipeline.answer(&tenant, " ").await,
        Err(RagError::InvalidQuestion(_))
    ));
    assert_eq!(*sink.recorded.lock().expect("record count"), 2);
}

/// Records every prompt that reached the provider.
struct RecordingProvider(Arc<Mutex<Vec<String>>>);

#[async_trait]
impl AiProvider for RecordingProvider {
    async fn prompt(&self, text: &str) -> Result<String, AiError> {
        self.0.lock().expect("prompts").push(text.to_string());
        Ok("grounded answer".to_string())
    }

    async fn chat(&self, _messages: &[Message]) -> Result<String, AiError> {
        Ok("unused".to_string())
    }

    async fn embed(&self, _text: &str) -> Result<Vec<f32>, AiError> {
        Ok(vec![1.0, 0.0])
    }
}

/// Answers with `contents` as retrieved documents under `config`; returns
/// the result, the audited outcome and the prompts sent.
async fn answer_documents(
    contents: &[String],
    config: RagConfig,
) -> (Result<RagAnswer, RagError>, RagAuditOutcome, Vec<String>) {
    let tenant = TenantContext::try_new("tenant:docs").expect("tenant");
    let documents = contents
        .iter()
        .enumerate()
        .map(|(index, content)| {
            RagDocument::try_new(&tenant, format!("doc-{index}"), content.as_str(), 1.0)
                .expect("doc")
        })
        .collect();
    let prompts = Arc::new(Mutex::new(Vec::new()));
    let audit = Arc::new(InMemoryRagAuditTrail::new(4).expect("audit"));
    let pipeline = RagPipeline::new(
        AiClient::new(RecordingProvider(Arc::clone(&prompts))),
        FixtureRetriever { documents },
        Arc::clone(&audit),
    )
    .with_config(config);
    let result = pipeline.answer(&tenant, "How do I add a logo?").await;
    let outcome = audit.entries().expect("audit")[0].event.outcome;
    let prompts = prompts.lock().expect("prompts").clone();
    (result, outcome, prompts)
}

#[tokio::test]
async fn the_included_part_of_a_document_is_checked_after_the_whole_is_masked() {
    // The budget ends inside the card number and before the remote image.
    let document = "Card: 4242 4242 4242 4242 and ![a](//evil.example/x)".to_string();
    let config = RagConfig::try_new(2, 16, 1_024).expect("config");
    let (result, outcome, prompts) = answer_documents(&[document], config).await;
    let answer = result.expect("the remote image is never sent");
    assert_eq!(outcome, RagAuditOutcome::Succeeded);
    assert_eq!(answer.sources()[0].included_chars(), 16);
    assert!(answer.sources()[0].truncated());
    // Masked before the cut: the first 16 characters hold no digit.
    assert_eq!(prompts.len(), 1);
    assert!(prompts[0].contains("Card: **** **** \n"), "{}", prompts[0]);
    assert!(!prompts[0].contains("evil"));

    // A remote image inside the included part still rejects the document.
    let document = "![a](//evil.example/x) and more".to_string();
    let (result, outcome, prompts) = answer_documents(&[document], config).await;
    assert!(
        matches!(result, Err(RagError::UnsafeContext { .. })),
        "{result:?}"
    );
    assert_eq!(outcome, RagAuditOutcome::ContextRejected);
    assert!(prompts.is_empty());
}

#[tokio::test]
async fn an_assembled_prompt_over_the_bound_is_refused_only_with_an_image() {
    let passage = |head: &str| {
        let mut text = head.to_string();
        while text.len() < 30_000 {
            text.push_str("plain words ");
        }
        text
    };
    let config = RagConfig::try_new(4, 32 * 1024, 128 * 1024).expect("config");
    let without = [passage(""), passage(""), passage("")];
    let (result, outcome, prompts) = answer_documents(&without, config).await;
    result.expect("no image, so the long prompt is read in full");
    assert_eq!(outcome, RagAuditOutcome::Succeeded);
    assert!(prompts[0].len() > MAX_READ_BYTES);

    // Each passage alone is within the bound and accepted; together with a
    // local image they are over it and refused unread.
    let with = [
        passage("![logo](assets/logo.png) "),
        passage(""),
        passage(""),
    ];
    let (result, outcome, prompts) = answer_documents(&with, config).await;
    assert!(
        matches!(
            &result,
            Err(RagError::Generation(AiError::BlockedByFirewall(code))) if code == "data_exfiltration"
        ),
        "{result:?}"
    );
    assert_eq!(outcome, RagAuditOutcome::ContextRejected);
    assert!(prompts.is_empty());
}
