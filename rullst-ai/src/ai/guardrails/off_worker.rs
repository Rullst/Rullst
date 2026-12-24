//! Reading large texts away from the async worker threads, so that one
//! request's text does not delay the other requests of a worker.
//!
//! The verdicts are those of the synchronous functions: this module only
//! chooses the thread that runs them.

use super::AiGuardrails;
use super::messages::{judge_messages, report_replaced};
use crate::ai::{AiError, Message};
use std::sync::{Arc, LazyLock};
use tokio::sync::{Semaphore, oneshot};

/// Text of at most this size, all messages of a request together, is read on
/// the thread that asks. Measured on a 4-CPU runner, handing a text over
/// takes about 0.04 ms, reading 2 KiB of ordinary text 0.04 to 0.14 ms and
/// the slowest 2 KiB found 2.7 ms: below this size the hand-over would cost
/// about what it saves. The slowest 64 KiB took 110 ms there.
pub(crate) const INLINE_BYTES: usize = 2 * 1024;

/// Readings at once, one per CPU: more would add memory and no throughput.
/// The others wait in arrival order.
static READINGS: LazyLock<Arc<Semaphore>> =
    LazyLock::new(|| Arc::new(Semaphore::new(reading_places())));

fn reading_places() -> usize {
    std::thread::available_parallelism().map_or(1, std::num::NonZero::get)
}

/// [`AiGuardrails::prepare`] for an async caller.
pub(crate) async fn prepare_text(text: &str) -> Result<String, AiError> {
    if reads_in_place(text.len()) {
        return AiGuardrails::prepare(text);
    }
    let text = text.to_string();
    on_own_thread(&READINGS, move |_| AiGuardrails::prepare(&text)).await?
}

/// Judges and masks the messages of a request ([`judge_messages`]), all of
/// them in one hand-over when they are large together.
pub(crate) async fn prepare_messages(messages: &[Message]) -> Result<Vec<Message>, AiError> {
    let bytes = messages.iter().map(|message| message.content.len()).sum();
    let judged = if reads_in_place(bytes) {
        judge_messages(messages, || true)?
    } else {
        let messages = messages.to_vec();
        on_own_thread(&READINGS, move |caller| {
            judge_messages(&messages, || caller.waits())
        })
        .await??
    };
    // Reported here: a subscriber or a span can belong to this task.
    report_replaced(&judged.replaced);
    Ok(judged.messages)
}

/// Runs `read`, which reads `bytes` of text, where [`prepare_text`] would.
pub(crate) async fn read<T: Send + 'static>(
    bytes: usize,
    read: impl Fn() -> T + Send + Sync + 'static,
) -> Result<T, AiError> {
    if reads_in_place(bytes) {
        return Ok(read());
    }
    on_own_thread(&READINGS, move |_| read()).await
}

/// Whether text of `bytes` is read on the calling thread: it is small, or
/// there is no Tokio runtime and so no worker to spare.
fn reads_in_place(bytes: usize) -> bool {
    bytes <= INLINE_BYTES || tokio::runtime::Handle::try_current().is_err()
}

/// Whether the caller of a reading still waits for it.
struct Caller<'a>(&'a dyn Fn() -> bool);

impl Caller<'_> {
    fn waits(&self) -> bool {
        (self.0)()
    }
}

/// Runs `read` on a thread of its own once one of `permits` is free. A
/// reading that does not finish is an error, never a pass.
///
/// Tokio's blocking pool would do, except that a caller already on it, as in
/// `Handle::block_on` from `spawn_blocking`, holds a pool thread while it
/// waits for another one: enough such callers fill the pool and wait forever.
/// A reading waits for nothing, so its thread always ends and frees its
/// permit, also when the caller was dropped meanwhile.
async fn on_own_thread<T: Send + 'static>(
    permits: &Arc<Semaphore>,
    read: impl Fn(&Caller) -> T + Send + Sync + 'static,
) -> Result<T, AiError> {
    let permit = Arc::clone(permits)
        .acquire_owned()
        .await
        .map_err(|_| unread())?;
    let read = Arc::new(read);
    let (reply, verdict) = oneshot::channel();
    let started = std::thread::Builder::new()
        .name("rullst-ai-guardrail".to_string())
        .spawn({
            let read = Arc::clone(&read);
            move || {
                let _permit = permit;
                let result = read(&Caller(&|| !reply.is_closed()));
                let _ = reply.send(result);
            }
        });
    match started {
        Ok(_) => verdict.await.map_err(|_| unread()),
        // No thread to be had: read late is better than not at all.
        Err(_) => Ok(read(&Caller(&|| true))),
    }
}

/// The error for a text whose reading did not finish: the text is not sent.
pub(super) fn unread() -> AiError {
    AiError::Other("the AI guardrail could not finish reading the text, which was not sent".into())
}

#[cfg(test)]
mod tests;
