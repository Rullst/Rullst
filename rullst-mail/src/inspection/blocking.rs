//! Runs the local inspector's scan of a large attachment off the async worker.

use super::{AttachmentInspectionError, LocalAttachmentInspector};
use crate::Attachment;
use std::sync::{Arc, LazyLock};
use tokio::sync::Semaphore;

/// Content of at least this size is scanned on Tokio's blocking pool. A
/// message holds at most 32 attachments, so at most 2 MiB of it is scanned
/// on the calling task.
const BLOCKING_SCAN_BYTES: usize = 64 * 1024;

/// Scans at once, one for each CPU: each holds its own copy of the content,
/// so more would add memory and no throughput.
static SCANS: LazyLock<Arc<Semaphore>> = LazyLock::new(|| {
    Arc::new(Semaphore::new(
        std::thread::available_parallelism().map_or(1, std::num::NonZero::get),
    ))
});

pub(super) async fn inspect(
    inspector: LocalAttachmentInspector,
    attachment: &Attachment,
) -> Result<(), AttachmentInspectionError> {
    // Without a Tokio runtime there is no blocking pool and no worker to spare.
    let runtime = tokio::runtime::Handle::try_current();
    let (Ok(runtime), true) = (runtime, attachment.content.len() >= BLOCKING_SCAN_BYTES) else {
        return inspector.inspect_local(attachment);
    };
    let permit = Arc::clone(&SCANS)
        .acquire_owned()
        .await
        .map_err(|_| AttachmentInspectionError::Unavailable)?;
    let attachment = attachment.clone();
    runtime
        .spawn_blocking(move || {
            // Kept until the scan ends, also when the caller stops waiting.
            let _permit = permit;
            inspector.inspect_local(&attachment)
        })
        .await
        .unwrap_or(Err(AttachmentInspectionError::Unavailable))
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
}
