//! The guardrail pass over the messages of one chat request.

use super::{AiGuardrails, PromptThreat};
use crate::ai::{AiError, Message};
use std::collections::BTreeMap;

/// Stands in for a stored message that the guardrail refuses. It says nothing
/// about the message and passes the guardrail itself, so a later pass of the
/// same request leaves it alone.
pub(super) const REPLACED_MESSAGE: &str = "[This earlier message is not available.]";

/// Judges and masks every message of a request, each on its own and once.
///
/// A refused message fails the request, except a [`replaceable`] one before
/// the last user message: the placeholder takes its place. The rest of the
/// request is judged first, so a refusal there costs no reading of the marked
/// history.
///
/// The mark stays on the returned messages. A built-in provider repeats this
/// pass on what the client sends it, where masking can have joined the words
/// of a trigger phrase in a stored message, and replaces that message too.
pub(crate) fn prepare_messages(messages: &[Message]) -> Result<Vec<Message>, AiError> {
    let new_from = messages
        .iter()
        .rposition(|message| message.role == "user")
        .unwrap_or(0);
    let mut prepared = messages.to_vec();
    let (history, new) = prepared.split_at_mut(new_from);

    for message in history
        .iter_mut()
        .filter(|message| !replaceable(message))
        .chain(new)
    {
        check_role(message)?;
        message.content = AiGuardrails::prepare(&message.content)?;
    }

    let mut replaced = BTreeMap::new();
    for message in history.iter_mut().filter(|message| replaceable(message)) {
        let report = AiGuardrails::inspect(&message.content);
        message.content = match report.threat {
            Some(threat) => {
                *replaced.entry(PromptThreat::code(threat)).or_insert(0_u64) += 1;
                REPLACED_MESSAGE.to_string()
            }
            None => report.redacted_text,
        };
    }
    for (reason, replaced) in replaced {
        tracing::info!(
            target: "rullst_ai::guardrail",
            reason,
            replaced,
            "stored chat messages refused by the AI guardrail were replaced in the request"
        );
    }
    Ok(prepared)
}

/// Whether a placeholder may stand for this message of the history: a marked
/// one that is conversation. A model must not answer without an instruction
/// it was given, so any other role is refused as an unmarked message is.
fn replaceable(message: &Message) -> bool {
    message.stored && matches!(message.role.as_str(), "user" | "assistant")
}

fn check_role(message: &Message) -> Result<(), AiError> {
    if matches!(message.role.as_str(), "system" | "user" | "assistant") {
        Ok(())
    } else {
        Err(AiError::InvalidMessageRole(message.role.clone()))
    }
}
