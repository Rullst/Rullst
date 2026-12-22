//! The bound on concurrent password work.

use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn work_beyond_the_limit_waits_and_all_of_it_finishes() {
    let permits = Arc::new(Semaphore::new(2));
    let running = Arc::new(AtomicUsize::new(0));
    let most = Arc::new(AtomicUsize::new(0));
    let calls: Vec<_> = (0..12)
        .map(|index| {
            let (permits, running, most) = (permits.clone(), running.clone(), most.clone());
            tokio::spawn(async move {
                bounded(&permits, move || {
                    let now = running.fetch_add(1, Ordering::SeqCst) + 1;
                    most.fetch_max(now, Ordering::SeqCst);
                    std::thread::sleep(Duration::from_millis(10));
                    running.fetch_sub(1, Ordering::SeqCst);
                    index
                })
                .await
                .unwrap()
            })
        })
        .collect();
    for (index, call) in calls.into_iter().enumerate() {
        assert_eq!(call.await.unwrap(), index);
    }
    assert_eq!(most.load(Ordering::SeqCst), 2);
    assert_eq!(permits.available_permits(), 2);
}

#[tokio::test]
async fn work_whose_caller_left_still_holds_its_permit() {
    let permits = Arc::new(Semaphore::new(1));
    let (started, has_started) = std::sync::mpsc::channel();
    let (finish, may_finish) = std::sync::mpsc::channel::<()>();
    let call = tokio::spawn({
        let permits = permits.clone();
        async move {
            bounded(&permits, move || {
                started.send(()).unwrap();
                let _ = may_finish.recv();
            })
            .await
        }
    });
    tokio::task::spawn_blocking(move || has_started.recv().unwrap())
        .await
        .unwrap();
    call.abort();
    assert!(call.await.unwrap_err().is_cancelled());
    assert_eq!(permits.available_permits(), 0);

    drop(finish);
    // Runs only once the abandoned work returned its permit.
    assert_eq!(bounded(&permits, || 7).await.unwrap(), 7);
}

#[tokio::test]
async fn a_panic_returns_its_permit() {
    let permits = Arc::new(Semaphore::new(1));
    let failed = bounded(&permits, || panic!("fixture")).await;
    assert!(failed.unwrap_err().is_panic());
    assert_eq!(bounded(&permits, || 7).await.unwrap(), 7);
}

/// Both public functions wait for the process-wide permits.
#[tokio::test]
async fn hashing_and_verifying_share_the_process_limit() {
    let limit = password_work_limit();
    let cpus = std::thread::available_parallelism().map_or(4, std::num::NonZeroUsize::get);
    assert_eq!(limit, cpus.clamp(4, 1024));

    let hash = hash_password("correct horse").unwrap();
    let all = PASSWORD_WORK
        .acquire_many(u32::try_from(limit).unwrap())
        .await
        .unwrap();
    let wait = Duration::from_millis(300);
    let hashing = tokio::time::timeout(wait, hash_password_async("correct horse"));
    let verifying = tokio::time::timeout(wait, verify_password_async("correct horse", &hash));
    let (hashing, verifying) = tokio::join!(hashing, verifying);
    assert!(hashing.is_err() && verifying.is_err());
    drop(all);
    assert!(verify_password_async("correct horse", hash).await);
    assert!(hash_password_async("correct horse").await.is_ok());
}
