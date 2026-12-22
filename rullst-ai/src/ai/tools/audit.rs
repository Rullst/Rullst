use super::{ToolExecutionError, ToolRisk};
use crate::ai::durable_audit::{
    DurableAuditError, DurableAuditLog, DurableAuditRecord, DurableAuditSnapshot, Reservation,
    discard_torn_tail,
};
use serde::{Deserialize, Serialize};
use std::{collections::VecDeque, path::PathBuf, sync::Mutex};

const TOOL_AUDIT_MAGIC: &[u8] = b"RULLST-AI-TOOL-AUDIT-V1\n";

/// Result classification stored by a [`ToolAuditSink`].
#[non_exhaustive]
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ToolAuditOutcome {
    Denied,
    Authorized,
    Succeeded,
    Failed,
}

/// Secret-free audit event for one dispatch decision or outcome.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[non_exhaustive]
pub struct ToolAuditEvent {
    pub principal: String,
    pub tool: String,
    pub risk: Option<ToolRisk>,
    /// Authenticated approver identity supplied by the application, when required.
    pub approved_by: Option<String>,
    /// Bounded application-supplied reason associated with the approval.
    pub approval_reason: Option<String>,
    pub outcome: ToolAuditOutcome,
}

/// Application-provided audit destination. An unavailable sink fails execution closed.
pub trait ToolAuditSink: Send + Sync {
    fn record(&self, event: ToolAuditEvent) -> Result<(), ToolExecutionError>;
}

/// Sequence-numbered event returned by the in-memory and durable tool trails.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[non_exhaustive]
pub struct RecordedToolAuditEvent {
    pub sequence: u64,
    pub event: ToolAuditEvent,
}

impl DurableAuditRecord for ToolAuditEvent {
    const MAGIC: &'static [u8] = TOOL_AUDIT_MAGIC;

    fn validate(&self) -> Result<(), &'static str> {
        if self.principal.trim().is_empty() || self.principal.len() > 256 {
            return Err("event has an invalid principal");
        }
        if self.tool.is_empty()
            || self.tool.len() > 64
            || !self
                .tool
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
        {
            return Err("event has an invalid tool identifier");
        }
        match (&self.approved_by, &self.approval_reason) {
            (None, None) => {}
            (Some(approver), Some(reason))
                if !approver.trim().is_empty()
                    && approver.len() <= 256
                    && !reason.trim().is_empty()
                    && reason.len() <= 2 * 1024 => {}
            _ => return Err("event has invalid approval evidence"),
        }
        if self.risk.is_none() && self.outcome != ToolAuditOutcome::Denied {
            return Err("event omits risk for a non-denied outcome");
        }
        Ok(())
    }
}

/// Bounded single-process durable tool audit trail.
///
/// An append returns only after the file was flushed (`sync_data`) through
/// its record; appends that run at the same time share one flush. The file
/// is validated on restart. An
/// `Authorized` record keeps room for its outcome (one record, and as many
/// bytes as the `Authorized` record), so a full quota refuses a call before
/// its tool runs rather than after. It is not a
/// multi-process writer, external SIEM, retention service, or authenticity
/// proof; the host owns directory permissions, rotation, backup, and delivery.
pub struct DurableToolAuditTrail {
    log: DurableAuditLog<ToolAuditEvent>,
}

impl DurableToolAuditTrail {
    /// Opens or creates a local tool audit file with the crate's 16 MiB ceiling.
    pub fn try_open(path: impl Into<PathBuf>) -> Result<Self, DurableAuditError> {
        DurableAuditLog::try_open(path).map(|log| Self { log })
    }

    /// Opens or creates a local tool audit file with a smaller explicit quota.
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
        discard_torn_tail::<ToolAuditEvent>(&path.into())
    }

    /// Re-reads and validates all durable entries in sequence order.
    ///
    /// It reads and hashes the whole file (up to 16 MiB) on the calling
    /// thread while appends wait, so it is a maintenance call: keep it off
    /// the request path, and from async code run it with
    /// `tokio::task::spawn_blocking`.
    pub fn entries(&self) -> Result<Vec<RecordedToolAuditEvent>, DurableAuditError> {
        self.log
            .entries()?
            .into_iter()
            .enumerate()
            .map(|(index, event)| {
                let sequence = u64::try_from(index)
                    .ok()
                    .and_then(|value| value.checked_add(1))
                    .ok_or(DurableAuditError::RecordCapacityExceeded)?;
                Ok(RecordedToolAuditEvent { sequence, event })
            })
            .collect()
    }

    /// Returns validated counters without exposing event bodies.
    pub fn snapshot(&self) -> Result<DurableAuditSnapshot, DurableAuditError> {
        self.log.snapshot()
    }
}

/// An `Authorized` record keeps room for the call's outcome, which uses it, so
/// a tool never runs when its outcome could not be recorded.
impl ToolAuditSink for DurableToolAuditTrail {
    fn record(&self, event: ToolAuditEvent) -> Result<(), ToolExecutionError> {
        let reservation = match event.outcome {
            ToolAuditOutcome::Authorized => Reservation::Keep,
            ToolAuditOutcome::Succeeded | ToolAuditOutcome::Failed => Reservation::Use,
            ToolAuditOutcome::Denied => Reservation::None,
        };
        self.log
            .append_reserving(event, reservation)
            .map_err(|error| ToolExecutionError::AuditUnavailable(error.to_string()))
    }
}

#[derive(Debug, Default)]
struct InMemoryAuditState {
    next_sequence: u64,
    events: VecDeque<RecordedToolAuditEvent>,
}

/// Bounded process-local audit sink for development and single-process tests.
///
/// It refuses the events [`DurableToolAuditTrail`] refuses, with the same
/// `AuditUnavailable` error. Single-process services can use
/// [`DurableToolAuditTrail`]. Multi-instance deployments should implement an
/// append-only shared sink.
#[derive(Debug)]
pub struct InMemoryToolAuditTrail {
    capacity: usize,
    state: Mutex<InMemoryAuditState>,
}

impl InMemoryToolAuditTrail {
    pub fn new(capacity: usize) -> Result<Self, ToolExecutionError> {
        if !(1..=1_000_000).contains(&capacity) {
            return Err(ToolExecutionError::InvalidPolicy(
                "tool audit capacity must be between 1 and 1000000".to_string(),
            ));
        }
        Ok(Self {
            capacity,
            state: Mutex::new(InMemoryAuditState::default()),
        })
    }

    pub fn entries(&self) -> Result<Vec<RecordedToolAuditEvent>, ToolExecutionError> {
        self.state
            .lock()
            .map(|state| state.events.iter().cloned().collect())
            .map_err(|_| {
                ToolExecutionError::AuditUnavailable("audit lock was poisoned".to_string())
            })
    }
}

impl ToolAuditSink for InMemoryToolAuditTrail {
    fn record(&self, event: ToolAuditEvent) -> Result<(), ToolExecutionError> {
        event.validate().map_err(|reason| {
            ToolExecutionError::AuditUnavailable(
                DurableAuditError::InvalidEvent { reason }.to_string(),
            )
        })?;
        let mut state = self.state.lock().map_err(|_| {
            ToolExecutionError::AuditUnavailable("audit lock was poisoned".to_string())
        })?;
        let sequence = state.next_sequence.checked_add(1).ok_or_else(|| {
            ToolExecutionError::AuditUnavailable("audit sequence exhausted".to_string())
        })?;
        state.next_sequence = sequence;
        if state.events.len() == self.capacity {
            state.events.pop_front();
        }
        state
            .events
            .push_back(RecordedToolAuditEvent { sequence, event });
        Ok(())
    }
}
