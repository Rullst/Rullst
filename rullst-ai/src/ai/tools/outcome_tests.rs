//! Every tool that runs has its outcome recorded: a tool that panics is
//! recorded as failed, and a durable trail keeps room for the outcome before
//! the tool runs.

use super::*;
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

/// A read-only tool whose `execute` panics.
struct PanickingTool;

impl AiTool for PanickingTool {
    fn name(&self) -> &str {
        "explode"
    }

    fn description(&self) -> &str {
        "Panic while running"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        Vec::new()
    }

    fn risk(&self) -> ToolRisk {
        ToolRisk::ReadOnly
    }

    fn execute(&self, _: Value) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        panic!("the tool failed unexpectedly");
    }
}

#[test]
fn a_tool_that_panics_is_recorded_as_failed() {
    let mut registry = ToolRegistry::new();
    registry.register(PanickingTool).expect("valid tool");
    let policy = ToolExecutionPolicy::new(["explode"]).expect("valid policy");
    let mut context =
        ToolExecutionContext::new("user-17", ["explode"], 2).expect("valid authorization");
    let audit = InMemoryToolAuditTrail::new(16).expect("valid audit trail");

    let result = registry.execute(
        "explode",
        serde_json::json!({}),
        &mut context,
        &policy,
        &audit,
    );

    assert_eq!(
        result,
        Err(ToolExecutionError::ExecutionFailed {
            tool: "explode".to_string()
        })
    );
    let outcomes = audit
        .entries()
        .expect("audit entries")
        .into_iter()
        .map(|entry| entry.event.outcome)
        .collect::<Vec<_>>();
    assert_eq!(
        outcomes,
        [ToolAuditOutcome::Authorized, ToolAuditOutcome::Failed]
    );
    assert_eq!(context.remaining_calls(), 1);
}

/// A destructive tool that counts its runs.
struct WipeTool(Arc<AtomicUsize>);

impl AiTool for WipeTool {
    fn name(&self) -> &str {
        "wipe"
    }

    fn description(&self) -> &str {
        "Delete a record"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        Vec::new()
    }

    fn risk(&self) -> ToolRisk {
        ToolRisk::Destructive
    }

    fn execute(&self, _: Value) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(serde_json::json!({"wiped": true}))
    }
}

/// A fresh path under the temporary directory; the caller removes it.
fn scratch(label: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock after epoch")
        .as_nanos();
    std::env::temp_dir().join(format!(
        "rullst-ai-tool-outcome-{label}-{}-{nonce}",
        std::process::id()
    ))
}

/// The trail's version header, `RULLST-AI-TOOL-AUDIT-V1` and a line feed.
const HEADER_BYTES: u64 = 24;

/// Runs one approved `wipe` call against a fresh durable trail of
/// `max_bytes`; returns the result, the tool's runs, the recorded outcomes
/// and the remaining call budget.
fn approved_wipe(
    label: &str,
    reason: &str,
    max_bytes: u64,
) -> (
    Result<Value, ToolExecutionError>,
    usize,
    Vec<ToolAuditOutcome>,
    usize,
) {
    let runs = Arc::new(AtomicUsize::new(0));
    let mut registry = ToolRegistry::new();
    registry
        .register(WipeTool(Arc::clone(&runs)))
        .expect("valid tool");
    let policy = ToolExecutionPolicy::new(["wipe"]).expect("valid policy");
    let mut context =
        ToolExecutionContext::new("ops-user", ["wipe"], 2).expect("valid authorization");
    let payload = serde_json::json!({});
    context.approve(
        HumanApproval::for_payload("wipe", &payload, "approver-1", reason).expect("approval"),
    );
    let path = scratch(label);
    let trail =
        DurableToolAuditTrail::try_open_with_max_bytes(&path, max_bytes).expect("trail opens");
    let result = registry.execute("wipe", payload, &mut context, &policy, &trail);
    let outcomes = trail
        .entries()
        .expect("trail reads back")
        .into_iter()
        .map(|entry| entry.event.outcome)
        .collect();
    let _ = std::fs::remove_file(&path);
    (
        result,
        runs.load(Ordering::SeqCst),
        outcomes,
        context.remaining_calls(),
    )
}

#[test]
fn a_destructive_tool_does_not_run_when_its_outcome_would_not_fit() {
    // A long approval reason makes one record larger than the 512-byte
    // minimum quota, so the quota can fit exactly one or two of them.
    let reason = "r".repeat(600);
    let authorized = ToolAuditEvent {
        principal: "ops-user".to_string(),
        tool: "wipe".to_string(),
        risk: Some(ToolRisk::Destructive),
        approved_by: Some("approver-1".to_string()),
        approval_reason: Some(reason.clone()),
        outcome: ToolAuditOutcome::Authorized,
    };
    // Length, digest and separators (75 bytes) around the JSON payload.
    let frame = 75 + serde_json::to_vec(&authorized).expect("event JSON").len() as u64;

    // Room for the `Authorized` record only: the tool must not run.
    let (result, runs, outcomes, remaining) =
        approved_wipe("one-frame", &reason, HEADER_BYTES + frame);
    assert!(
        matches!(&result, Err(ToolExecutionError::AuditUnavailable(_))),
        "{result:?}"
    );
    assert_eq!((runs, outcomes, remaining), (0, Vec::new(), 2));

    // Room for both records: the call runs and both are recorded.
    let (result, runs, outcomes, remaining) =
        approved_wipe("two-frames", &reason, HEADER_BYTES + 2 * frame);
    assert_eq!(result, Ok(serde_json::json!({"wiped": true})));
    assert_eq!(
        (runs, outcomes, remaining),
        (
            1,
            vec![ToolAuditOutcome::Authorized, ToolAuditOutcome::Succeeded],
            1
        )
    );
}
