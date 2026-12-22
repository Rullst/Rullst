//! Secret-minimized audit contract for bounded RAG operations.

use crate::ai::durable_audit::{
    DurableAuditError, DurableAuditLog, DurableAuditRecord, DurableAuditSnapshot, Reservation,
    discard_torn_tail,
};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

/// The future [`RagAuditSink::record_async`] returns.
pub type RagAuditFuture<'a> = Pin<Box<dyn Future<Output = Result<(), RagAuditError>> + Send + 'a>>;

const RAG_AUDIT_MAGIC: &[u8] = b"RULLST-AI-RAG-AUDIT-V1\n";

/// Final outcome recorded for one RAG operation.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum RagAuditOutcome {
    /// The question was empty or exceeded the bounded input contract.
    QuestionRejected,
    /// Embedding or input guardrails failed.
    EmbeddingFailed,
    /// The application-provided retriever failed.
    RetrievalFailed,
    /// A retrieved document violated a tenant, size, score, or guardrail boundary.
    ContextRejected,
    /// Retrieval produced no context that fit the configured budget.
    NoContext,
    /// Model generation or response validation failed.
    GenerationFailed,
    /// Retrieval, generation, validation, and audit all succeeded.
    Succeeded,
}

/// Secret-minimized evidence for one RAG attempt.
///
/// Question text, context, embeddings, model output, and provider error bodies are deliberately
/// absent. `query_sha256` is a correlation digest, not encryption, and can still be susceptible to
/// guessing for low-entropy questions.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[non_exhaustive]
pub struct RagAuditEvent {
    /// Tenant selected by trusted authentication context.
    pub tenant_id: String,
    /// Lowercase SHA-256 digest of the original question.
    pub query_sha256: String,
    /// Number of documents returned by the retriever.
    pub retrieved_documents: usize,
    /// Number of documents included within the context budget.
    pub included_documents: usize,
    /// Unicode scalar count included in the generated prompt context.
    pub context_chars: usize,
    /// Bounded operation outcome without provider or document content.
    pub outcome: RagAuditOutcome,
}

/// Failure returned by an application-provided RAG audit sink.
#[derive(Debug, Clone, thiserror::Error, PartialEq, Eq)]
#[error("RAG audit unavailable: {0}")]
#[non_exhaustive]
pub struct RagAuditError(pub String);

impl RagAuditError {
    /// The error an audit sink returns when it cannot record an event. The
    /// struct is `#[non_exhaustive]` since 13.0.0-alpha.6, so sinks outside
    /// this crate build it here.
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

/// Application-provided RAG audit destination. An unavailable sink fails the operation closed.
pub trait RagAuditSink: Send + Sync {
    /// Records one terminal event without raw question, context, embedding, or answer data.
    fn record(&self, event: RagAuditEvent) -> Result<(), RagAuditError>;

    /// Records one event from async code; [`RagPipeline::answer`] calls
    /// this (since 13.1). The default runs [`record`](Self::record) on the
    /// calling task. A sink that blocks (a file flush, a database write)
    /// overrides it to do that work where it does not hold a runtime worker,
    /// as [`DurableRagAuditTrail`] does.
    ///
    /// [`RagPipeline::answer`]: super::RagPipeline::answer
    fn record_async(&self, event: RagAuditEvent) -> RagAuditFuture<'_> {
        Box::pin(std::future::ready(self.record(event)))
    }
}

impl<T> RagAuditSink for Arc<T>
where
    T: RagAuditSink + ?Sized,
{
    fn record(&self, event: RagAuditEvent) -> Result<(), RagAuditError> {
        (**self).record(event)
    }

    fn record_async(&self, event: RagAuditEvent) -> RagAuditFuture<'_> {
        (**self).record_async(event)
    }
}

/// Sequence-numbered event returned by the in-memory and durable RAG trails.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[non_exhaustive]
pub struct RecordedRagAuditEvent {
    /// Monotonic sequence within this trail.
    pub sequence: u64,
    /// Recorded secret-minimized event.
    pub event: RagAuditEvent,
}

impl DurableAuditRecord for RagAuditEvent {
    const MAGIC: &'static [u8] = RAG_AUDIT_MAGIC;

    fn validate(&self) -> Result<(), &'static str> {
        if self.tenant_id.is_empty()
            || self.tenant_id.len() > 128
            || !self.tenant_id.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b':')
            })
        {
            return Err("event has an invalid tenant identifier");
        }
        if self.query_sha256.len() != 64
            || !self
                .query_sha256
                .bytes()
                .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
        {
            return Err("event has an invalid query digest");
        }
        if self.included_documents > 32 || self.included_documents > self.retrieved_documents {
            return Err("event has invalid document counts");
        }
        if self.context_chars > 128 * 1024 {
            return Err("event exceeds the context character limit");
        }
        Ok(())
    }
}

/// Bounded single-process durable RAG audit trail.
///
/// An append returns only after the file was flushed (`sync_data`) through
/// its record; appends that run at the same time share one flush. Through
/// [`RagAuditSink::record_async`], which [`RagPipeline::answer`] uses, the
/// write and flush run on Tokio's blocking pool rather than on a runtime
/// worker (since 13.1); [`RagAuditSink::record`] still runs them on the
/// calling thread. The file is validated on restart. It is not a
/// multi-process writer, external SIEM, retention service, or authenticity
/// proof; the host owns directory permissions, rotation, backup, and delivery.
///
/// [`RagPipeline::answer`]: super::RagPipeline::answer
pub struct DurableRagAuditTrail {
    log: DurableAuditLog<RagAuditEvent>,
}

impl DurableRagAuditTrail {
    /// Opens or creates a local RAG audit file with the crate's 16 MiB ceiling.
    pub fn try_open(path: impl Into<PathBuf>) -> Result<Self, DurableAuditError> {
        DurableAuditLog::try_open(path).map(|log| Self { log })
    }

    /// Opens or creates a local RAG audit file with a smaller explicit quota.
    pub fn try_open_with_max_bytes(
        path: impl Into<PathBuf>,
        max_bytes: u64,
    ) -> Result<Self, DurableAuditError> {
        DurableAuditLog::try_open_with_max_bytes(path, max_bytes).map(|log| Self { log })
    }

    /// Removes an append that a crash or power loss cut short, so that the
    /// file opens again, and returns how many bytes were removed (0 when the
    /// file is complete or missing). Since 13.1.
    ///
    /// Call it before opening the file. While a trail has the file open it
    /// fails with [`DurableAuditError::InUse`] and changes nothing. A trail
    /// of 13.0 or 13.1.0-rc.1 does not take that lock (on Windows it is still
    /// noticed), so stop those processes first.
    ///
    /// It removes only a beginning of one record, or zeros no longer than one
    /// record, after the last complete one: bytes of an append that never
    /// returned `Ok`, or damage that looks the same. An intact last record
    /// that lost only its newline is kept and gets the newline back. Any
    /// other defect is [`DurableAuditError::CorruptRecord`], and the file is
    /// left as it was.
    pub fn discard_torn_tail(path: impl Into<PathBuf>) -> Result<u64, DurableAuditError> {
        discard_torn_tail::<RagAuditEvent>(&path.into())
    }

    /// Re-reads and validates all durable entries in sequence order.
    ///
    /// It reads and hashes the whole file (up to 16 MiB) on the calling
    /// thread while appends wait, so it is a maintenance call: keep it off
    /// the request path, and from async code run it with
    /// `tokio::task::spawn_blocking`.
    pub fn entries(&self) -> Result<Vec<RecordedRagAuditEvent>, DurableAuditError> {
        self.log
            .entries()?
            .into_iter()
            .enumerate()
            .map(|(index, event)| {
                let sequence = u64::try_from(index)
                    .ok()
                    .and_then(|value| value.checked_add(1))
                    .ok_or(DurableAuditError::RecordCapacityExceeded)?;
                Ok(RecordedRagAuditEvent { sequence, event })
            })
            .collect()
    }

    /// Returns validated counters without exposing event bodies.
    pub fn snapshot(&self) -> Result<DurableAuditSnapshot, DurableAuditError> {
        self.log.snapshot()
    }
}

impl RagAuditSink for DurableRagAuditTrail {
    fn record(&self, event: RagAuditEvent) -> Result<(), RagAuditError> {
        self.log
            .append(event)
            .map_err(|error| RagAuditError(error.to_string()))
    }

    fn record_async(&self, event: RagAuditEvent) -> RagAuditFuture<'_> {
        Box::pin(async move {
            self.log
                .append_off_worker(event, Reservation::None)
                .await
                .map_err(|error| RagAuditError(error.to_string()))
        })
    }
}

#[derive(Debug, Default)]
struct InMemoryRagAuditState {
    next_sequence: u64,
    events: VecDeque<RecordedRagAuditEvent>,
}

/// Bounded process-local RAG audit trail for development and tests.
///
/// Single-process services can use [`DurableRagAuditTrail`]. Multi-instance
/// deployments should provide an append-only shared implementation.
#[derive(Debug)]
pub struct InMemoryRagAuditTrail {
    capacity: usize,
    state: Mutex<InMemoryRagAuditState>,
}

impl InMemoryRagAuditTrail {
    /// Creates a bounded audit trail.
    pub fn new(capacity: usize) -> Result<Self, RagAuditError> {
        if capacity == 0 || capacity > 1_000_000 {
            return Err(RagAuditError(
                "in-memory RAG audit capacity must be between 1 and 1,000,000".to_string(),
            ));
        }
        Ok(Self {
            capacity,
            state: Mutex::new(InMemoryRagAuditState::default()),
        })
    }

    /// Returns a stable snapshot of retained entries.
    pub fn entries(&self) -> Result<Vec<RecordedRagAuditEvent>, RagAuditError> {
        self.state
            .lock()
            .map(|state| state.events.iter().cloned().collect())
            .map_err(|_| RagAuditError("in-memory RAG audit lock was poisoned".to_string()))
    }
}

impl RagAuditSink for InMemoryRagAuditTrail {
    fn record(&self, event: RagAuditEvent) -> Result<(), RagAuditError> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| RagAuditError("in-memory RAG audit lock was poisoned".to_string()))?;
        let sequence = state
            .next_sequence
            .checked_add(1)
            .ok_or_else(|| RagAuditError("in-memory RAG audit sequence exhausted".to_string()))?;
        state.next_sequence = sequence;
        if state.events.len() == self.capacity {
            state.events.pop_front();
        }
        state
            .events
            .push_back(RecordedRagAuditEvent { sequence, event });
        Ok(())
    }
}
