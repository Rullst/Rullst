//! Explicitly authorized local tool dispatch for AI-assisted workflows.
//!
//! Provider-native tool calling is not implemented by the built-in transports.
//! This module exposes a local registry whose execution path requires an exact
//! allowlist, caller authorization, bounded JSON, a call budget, and an audit
//! sink. Destructive and financial tools additionally require a one-use approval
//! record. The application remains responsible for authenticating the principal
//! and the human approver.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

mod audit;
mod policy;
mod validation;
pub use audit::{
    DurableToolAuditTrail, InMemoryToolAuditTrail, RecordedToolAuditEvent, ToolAuditEvent,
    ToolAuditOutcome, ToolAuditSink,
};
pub use policy::{HumanApproval, ToolExecutionContext, ToolExecutionPolicy};
use validation::{audited_tool_name, serialized_size, validate_payload, validate_tool};

/// Representation of a parameter in an AI tool's bounded JSON schema.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[non_exhaustive]
pub struct ToolParam {
    pub name: String,
    pub param_type: String,
    pub description: String,
    pub required: bool,
}

impl ToolParam {
    /// A parameter of an [`AiTool`]: its name, JSON type (`string`, `number`,
    /// `integer`, `boolean`, `object`, `array` or `null`), description and
    /// whether a call must provide it. The struct is `#[non_exhaustive]` since
    /// 13.0.0-alpha.6, so tools outside this crate build it here.
    pub fn new(
        name: impl Into<String>,
        param_type: impl Into<String>,
        description: impl Into<String>,
        required: bool,
    ) -> Self {
        Self {
            name: name.into(),
            param_type: param_type.into(),
            description: description.into(),
            required,
        }
    }
}

/// Operational impact assigned by the tool implementation.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ToolRisk {
    ReadOnly,
    Mutating,
    Destructive,
    Financial,
}

impl ToolRisk {
    const fn requires_human_approval(self) -> bool {
        matches!(self, Self::Destructive | Self::Financial)
    }
}

/// Trait implemented by a Rust function or struct exposed as a local AI tool.
pub trait AiTool: Send + Sync {
    fn name(&self) -> &str;
    fn description(&self) -> &str;
    fn parameters(&self) -> Vec<ToolParam>;
    /// Declares the tool's operational impact. This has no permissive default.
    fn risk(&self) -> ToolRisk;
    fn execute(&self, payload: Value) -> Result<Value, Box<dyn std::error::Error + Send + Sync>>;
}

/// Typed failures from registry configuration or guarded tool execution.
#[non_exhaustive]
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ToolExecutionError {
    #[error("invalid tool policy: {0}")]
    InvalidPolicy(String),
    #[error("tool '{0}' is already registered")]
    DuplicateTool(String),
    /// Carries the requested name, or an `invalid-tool-<digest>` placeholder
    /// when the requested name is not a valid tool identifier.
    #[error("tool '{0}' is not registered")]
    ToolNotFound(String),
    #[error("principal is not authorized to execute tool '{tool}'")]
    Unauthorized { tool: String },
    #[error("tool '{tool}' requires a one-use human approval")]
    HumanApprovalRequired { tool: String },
    #[error("human approval for tool '{tool}' does not match the exact payload")]
    ApprovalPayloadMismatch { tool: String },
    #[error("tool call budget is exhausted")]
    CallBudgetExhausted,
    #[error("tool input is {actual} bytes; limit is {limit} bytes")]
    InputTooLarge { actual: usize, limit: usize },
    #[error("tool output is {actual} bytes; limit is {limit} bytes")]
    OutputTooLarge { actual: usize, limit: usize },
    #[error("invalid payload for tool '{tool}': {reason}")]
    InvalidPayload { tool: String, reason: String },
    #[error("tool '{tool}' execution failed")]
    ExecutionFailed { tool: String },
    #[error("tool audit trail is unavailable: {0}")]
    AuditUnavailable(String),
    /// The tool was executed, but the audit sink rejected its outcome record.
    ///
    /// Unlike [`ToolExecutionError::AuditUnavailable`], any side effect may
    /// already have happened. `outcome` is the record that could not be stored
    /// and `reason` is the sink's diagnostic. The tool output is discarded; do
    /// not repeat the call without reconciling with the tool's own records.
    #[error("tool '{tool}' ran but its {outcome:?} outcome could not be audited: {reason}")]
    OutcomeUnaudited {
        tool: String,
        outcome: ToolAuditOutcome,
        reason: String,
    },
}

/// Registry of locally implemented tools. Every execution requires a policy,
/// authorization context, and audit sink.
#[derive(Default)]
pub struct ToolRegistry {
    tools: BTreeMap<String, Box<dyn AiTool>>,
}

impl ToolRegistry {
    pub fn new() -> Self {
        Self {
            tools: BTreeMap::new(),
        }
    }

    pub fn register<T: AiTool + 'static>(&mut self, tool: T) -> Result<(), ToolExecutionError> {
        validate_tool(&tool)?;
        let name = tool.name().to_string();
        if self.tools.contains_key(&name) {
            return Err(ToolExecutionError::DuplicateTool(name));
        }
        self.tools.insert(name, Box::new(tool));
        Ok(())
    }

    /// Exports schemas only for tools selected by the exact execution policy.
    pub fn export_openai_schema(&self, policy: &ToolExecutionPolicy) -> Value {
        let tools_json = self
            .tools
            .values()
            .filter(|tool| policy.allows(tool.name()))
            .map(|tool| {
                let mut properties = serde_json::Map::new();
                let mut required_fields = Vec::new();
                for param in tool.parameters() {
                    properties.insert(
                        param.name.clone(),
                        serde_json::json!({
                            "type": param.param_type,
                            "description": param.description
                        }),
                    );
                    if param.required {
                        required_fields.push(param.name);
                    }
                }
                serde_json::json!({
                    "type": "function",
                    "function": {
                        "name": tool.name(),
                        "description": tool.description(),
                        "parameters": {
                            "type": "object",
                            "properties": properties,
                            "required": required_fields,
                            "additionalProperties": false
                        }
                    }
                })
            })
            .collect::<Vec<_>>();
        Value::Array(tools_json)
    }

    /// Executes a tool only after every authorization and validation gate passes.
    ///
    /// The tool runs synchronously on the caller's thread, so it must bound its
    /// own I/O. The audit records do too: [`DurableToolAuditTrail`] flushes its
    /// file for each one. From async code, call this through
    /// `tokio::task::spawn_blocking` so neither holds a runtime worker. A tool that panics is recorded as `Failed` and the call returns
    /// [`ToolExecutionError::ExecutionFailed`] (13.1), unless the application
    /// is built with `panic = "abort"`, which ends the process instead.
    pub fn execute(
        &self,
        name: &str,
        payload: Value,
        context: &mut ToolExecutionContext,
        policy: &ToolExecutionPolicy,
        audit: &dyn ToolAuditSink,
    ) -> Result<Value, ToolExecutionError> {
        let tool = match self.tools.get(name) {
            Some(tool) => tool,
            None => {
                let recorded = audited_tool_name(name);
                return Err(deny(
                    audit,
                    context,
                    &recorded,
                    None,
                    ToolExecutionError::ToolNotFound(recorded.clone()),
                ));
            }
        };
        let risk = tool.risk();
        if !policy.allows(name) || !context.is_authorized(name) {
            return Err(deny(
                audit,
                context,
                name,
                Some(risk),
                ToolExecutionError::Unauthorized {
                    tool: name.to_string(),
                },
            ));
        }
        if context.remaining_calls == 0 {
            return Err(deny(
                audit,
                context,
                name,
                Some(risk),
                ToolExecutionError::CallBudgetExhausted,
            ));
        }

        let input_size = serialized_size(&payload, name)?;
        if input_size > policy.max_input_bytes {
            return Err(deny(
                audit,
                context,
                name,
                Some(risk),
                ToolExecutionError::InputTooLarge {
                    actual: input_size,
                    limit: policy.max_input_bytes,
                },
            ));
        }
        validate_payload(name, &payload, &tool.parameters())
            .map_err(|error| deny(audit, context, name, Some(risk), error))?;

        let approval = if risk.requires_human_approval() {
            match context.consume_matching_approval(name, &payload) {
                Ok(Some(approval)) => Some(approval),
                Ok(None) => {
                    return Err(deny(
                        audit,
                        context,
                        name,
                        Some(risk),
                        ToolExecutionError::HumanApprovalRequired {
                            tool: name.to_string(),
                        },
                    ));
                }
                Err(error) => {
                    return Err(deny(audit, context, name, Some(risk), error));
                }
            }
        } else {
            None
        };

        if let Err(error) = audit.record(audit_event(
            context,
            name,
            Some(risk),
            approval.as_ref(),
            ToolAuditOutcome::Authorized,
        )) {
            // The tool did not run, so a retry may still use the approval.
            if let Some(approval) = approval {
                context.approve(approval);
            }
            return Err(error);
        }
        context.remaining_calls -= 1;

        // From here on the tool has run, so an audit failure must not look
        // like the pre-execution `AuditUnavailable` denial.
        let record_outcome = |outcome| {
            audit
                .record(audit_event(
                    context,
                    name,
                    Some(risk),
                    approval.as_ref(),
                    outcome,
                ))
                .map_err(|error| unaudited_outcome(name, outcome, error))
        };
        // A panicking tool is a failed call: the unwind stops here so that
        // its outcome is recorded and the caller gets `ExecutionFailed`.
        let run = std::panic::AssertUnwindSafe(|| tool.execute(payload));
        let output = match std::panic::catch_unwind(run) {
            Ok(Ok(output)) => output,
            Ok(Err(_)) | Err(_) => {
                record_outcome(ToolAuditOutcome::Failed)?;
                return Err(ToolExecutionError::ExecutionFailed {
                    tool: name.to_string(),
                });
            }
        };
        let output_size = serialized_size(&output, name)?;
        if output_size > policy.max_output_bytes {
            record_outcome(ToolAuditOutcome::Failed)?;
            return Err(ToolExecutionError::OutputTooLarge {
                actual: output_size,
                limit: policy.max_output_bytes,
            });
        }
        record_outcome(ToolAuditOutcome::Succeeded)?;
        Ok(output)
    }

    pub fn len(&self) -> usize {
        self.tools.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tools.is_empty()
    }
}

fn audit_event(
    context: &ToolExecutionContext,
    tool: &str,
    risk: Option<ToolRisk>,
    approval: Option<&HumanApproval>,
    outcome: ToolAuditOutcome,
) -> ToolAuditEvent {
    ToolAuditEvent {
        principal: context.principal.clone(),
        tool: tool.to_string(),
        risk,
        approved_by: approval.map(|approval| approval.approver().to_string()),
        approval_reason: approval.map(|approval| approval.reason().to_string()),
        outcome,
    }
}

fn unaudited_outcome(
    tool: &str,
    outcome: ToolAuditOutcome,
    error: ToolExecutionError,
) -> ToolExecutionError {
    let reason = match error {
        ToolExecutionError::AuditUnavailable(reason) => reason,
        other => other.to_string(),
    };
    ToolExecutionError::OutcomeUnaudited {
        tool: tool.to_string(),
        outcome,
        reason,
    }
}

fn deny(
    audit: &dyn ToolAuditSink,
    context: &ToolExecutionContext,
    tool: &str,
    risk: Option<ToolRisk>,
    error: ToolExecutionError,
) -> ToolExecutionError {
    match audit.record(audit_event(
        context,
        tool,
        risk,
        None,
        ToolAuditOutcome::Denied,
    )) {
        Ok(()) => error,
        Err(audit_error) => audit_error,
    }
}

#[cfg(test)]
mod approval_tests;
#[cfg(test)]
mod outcome_tests;
#[cfg(test)]
mod tests;

#[cfg(kani)]
#[cfg_attr(mutants, mutants::skip)]
mod kani_proofs {
    use super::*;

    #[kani::proof]
    fn proof_tool_param_instantiation() {
        let required: bool = kani::any();
        let param = ToolParam {
            name: "param".to_string(),
            param_type: "string".to_string(),
            description: "description".to_string(),
            required,
        };
        assert_eq!(param.required, required);
    }
}
