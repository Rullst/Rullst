//! The guardrail pass over the messages of one chat request.

use super::off_worker::unread;
use super::{AiGuardrails, PromptThreat};
use crate::ai::{AiError, Message};
use std::collections::BTreeMap;

/// Stands in for a stored message that the guardrail refuses. It says nothing
/// about the message and passes the guardrail itself, so a later pass of the
/// same request leaves it alone.
pub(super) const REPLACED_MESSAGE: &str = "[This earlier message is not available.]";

/// The messages of a request that may be sent, and what was replaced in them.
#[derive(Debug)]
pub(super) struct Judged {
    pub(super) messages: Vec<Message>,
    /// How many messages each threat code replaced.
    pub(super) replaced: BTreeMap<&'static str, u64>,
}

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
///
/// Stops with an error before the next message once `caller_waits` is false.
pub(super) fn judge_messages(
    messages: &[Message],
    caller_waits: impl Fn() -> bool,
) -> Result<Judged, AiError> {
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
        still_waited_for(&caller_waits)?;
        check_role(message)?;
        message.content = AiGuardrails::prepare(&message.content)?;
    }

    let mut replaced = BTreeMap::new();
    for message in history.iter_mut().filter(|message| replaceable(message)) {
        still_waited_for(&caller_waits)?;
        let report = AiGuardrails::inspect(&message.content);
        message.content = match report.threat {
            Some(threat) => {
                *replaced.entry(PromptThreat::code(threat)).or_insert(0_u64) += 1;
                REPLACED_MESSAGE.to_string()
            }
            None => report.redacted_text,
        };
    }
    Ok(Judged {
        messages: prepared,
        replaced,
    })
}

/// Logs how many stored messages were replaced, by reason and without text.
pub(super) fn report_replaced(replaced: &BTreeMap<&'static str, u64>) {
    for (reason, replaced) in replaced {
        tracing::info!(
            target: "rullst_ai::guardrail",
            reason,
            replaced,
            "stored chat messages refused by the AI guardrail were replaced in the request"
        );
    }
}

fn still_waited_for(caller_waits: impl Fn() -> bool) -> Result<(), AiError> {
    if caller_waits() {
        Ok(())
    } else {
        Err(unread())
    }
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
