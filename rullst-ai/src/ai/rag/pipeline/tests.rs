use super::*;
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
