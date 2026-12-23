//! `InMemoryRagRetriever::retrieve` copies the passages it returns, not every
//! document of the tenant. This test binary counts allocated bytes.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use rullst_ai::ai::rag::{InMemoryRagRetriever, RagDocument, RagRetriever};
use rullst_core::security::TenantContext;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

static ALLOCATED: AtomicUsize = AtomicUsize::new(0);

struct CountingAllocator;

// SAFETY: every call is forwarded unchanged to `System`.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATED.fetch_add(layout.size(), Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

#[tokio::test]
async fn retrieval_allocates_for_the_passages_it_returns() {
    const DOCUMENTS: usize = 200;
    const CONTENT: usize = 32 * 1024;
    let tenant = TenantContext::try_new("tenant-a").unwrap();
    let retriever = InMemoryRagRetriever::try_new(DOCUMENTS, 2).unwrap();
    for index in 0..DOCUMENTS {
        let document =
            RagDocument::try_new(&tenant, format!("doc-{index}"), "x".repeat(CONTENT), 0.0)
                .unwrap();
        let vector = vec![1.0, index as f32];
        retriever.upsert(&tenant, document, vector).unwrap();
    }

    let before = ALLOCATED.load(Ordering::Relaxed);
    let found = retriever.retrieve(&tenant, &[1.0, 0.0], 3).await.unwrap();
    let allocated = ALLOCATED.load(Ordering::Relaxed) - before;

    let ids: Vec<&str> = found.iter().map(RagDocument::id).collect();
    assert_eq!(ids, ["doc-0", "doc-1", "doc-2"]);
    assert!(found[0].score() > found[1].score());
    assert!(allocated < 5 * CONTENT, "allocated {allocated} bytes");
}
