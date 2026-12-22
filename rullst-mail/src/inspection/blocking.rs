//! Runs the local inspector's scan of a large attachment off the async worker.

use super::{AttachmentInspectionError, LocalAttachmentInspector};
use crate::Attachment;
use std::sync::{Arc, LazyLock};
use tokio::sync::Semaphore;

/// Content of at least this size is scanned on its own thread. A
/// message holds at most 32 attachments, so at most 2 MiB of it is scanned
/// on the calling task.
const BLOCKING_SCAN_BYTES: usize = 65_536;

/// Scans at once, one for each CPU: each holds its own copy of the content,
/// so more would add memory and no throughput.
static SCANS: LazyLock<Arc<Semaphore>> = LazyLock::new(|| {
    Arc::new(Semaphore::new(
        std::thread::available_parallelism().map_or(1, std::num::NonZero::get),
    ))
});

/// Scans a large attachment on a thread of its own. Tokio's blocking pool
/// would do, except that a caller already on it, as in `Handle::block_on`
/// from `spawn_blocking`, holds a pool thread while it waits for another one:
/// enough such callers fill the pool and wait forever. A scan waits for
/// nothing, so its thread always ends and frees its permit.
pub(super) async fn inspect(
    inspector: LocalAttachmentInspector,
    attachment: &Attachment,
) -> Result<(), AttachmentInspectionError> {
    // Without a Tokio runtime there is no worker to spare.
    let in_place = tokio::runtime::Handle::try_current().is_err();
    if in_place || attachment.content.len() < BLOCKING_SCAN_BYTES {
        return inspector.inspect_local(attachment);
    }
    let permit = Arc::clone(&SCANS)
        .acquire_owned()
        .await
        .map_err(|_| AttachmentInspectionError::Unavailable)?;
    let (verdict, scanned) = tokio::sync::oneshot::channel();
    let copy = attachment.clone();
    let thread = std::thread::Builder::new().name("rullst-mail-scan".to_string());
    let started = thread.spawn(move || {
        // Kept until the scan ends, also when the caller stops waiting.
        let _permit = permit;
        let _ = verdict.send(inspector.inspect_local(&copy));
    });
    match started {
        Ok(_) => scanned
            .await
            .unwrap_or(Err(AttachmentInspectionError::Unavailable)),
        // No thread to be had: scanning late is better than not at all.
        Err(_) => inspector.inspect_local(attachment),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AttachmentInspector;
    use std::future::Future;
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};

    fn text(bytes: usize) -> Attachment {
        Attachment::new("notes.txt", vec![b'a'; bytes], "text/plain")
    }

    fn first_poll(attachment: &Attachment) -> Poll<Result<(), AttachmentInspectionError>> {
        let inspector = LocalAttachmentInspector::strict();
        let mut inspection = pin!(inspector.inspect(attachment));
        inspection
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
    }

    #[tokio::test]
    async fn only_a_large_attachment_leaves_the_calling_task() {
        assert_eq!(
            first_poll(&text(BLOCKING_SCAN_BYTES - 1)),
            Poll::Ready(Ok(()))
        );
        assert!(first_poll(&text(BLOCKING_SCAN_BYTES)).is_pending());
    }

    #[tokio::test]
    async fn a_large_attachment_keeps_its_verdict() {
        let inspector = LocalAttachmentInspector::strict();
        let mut attachment = text(BLOCKING_SCAN_BYTES);
        assert_eq!(inspector.inspect(&attachment).await, Ok(()));
        attachment.content.push(0);
        assert_eq!(
            inspector.inspect(&attachment).await,
            Err(AttachmentInspectionError::Rejected("binary_text_content"))
        );
    }

    #[test]
    fn without_a_runtime_the_scan_runs_in_place() {
        assert_eq!(first_poll(&text(BLOCKING_SCAN_BYTES)), Poll::Ready(Ok(())));
    }

    /// Every thread of the blocking pool is taken by a caller that waits for
    /// its own scan, as a synchronous handler does with `Handle::block_on`.
    #[test]
    fn callers_that_fill_the_blocking_pool_still_get_their_verdict() {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .max_blocking_threads(2)
            .build()
            .expect("runtime");
        let (done, verdicts) = std::sync::mpsc::channel();
        let both = Arc::new(std::sync::Barrier::new(2));
        for _ in 0..2 {
            let (handle, done, both) = (runtime.handle().clone(), done.clone(), both.clone());
            runtime.spawn_blocking(move || {
                both.wait();
                let attachment = text(BLOCKING_SCAN_BYTES);
                let inspector = LocalAttachmentInspector::strict();
                let _ = done.send(handle.block_on(inspector.inspect(&attachment)));
            });
        }
        for _ in 0..2 {
            let verdict = verdicts.recv_timeout(std::time::Duration::from_secs(20));
            assert_eq!(verdict, Ok(Ok(())));
        }
    }
}
