//! Every tool that runs has its outcome recorded: a tool that panics is
//! recorded as failed.

use super::*;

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
