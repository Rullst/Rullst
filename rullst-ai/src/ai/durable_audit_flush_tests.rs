//! Group commit, and appends that run off the runtime's worker.
use super::super::{DurableAuditError, DurableAuditLog, DurableAuditRecord, Reservation};
use serde::{Deserialize, Serialize};
use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Entry {
    n: u32,
}

impl DurableAuditRecord for Entry {
    const MAGIC: &'static [u8] = b"TEST-FLUSH-V1\n";

    fn validate(&self) -> Result<(), &'static str> {
        Ok(())
    }
}

/// A fresh path under the temporary directory; the caller removes it.
fn scratch(label: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock after epoch")
        .as_nanos();
    std::env::temp_dir().join(format!(
        "rullst-ai-flush-{label}-{}-{nonce}",
        std::process::id()
    ))
}

/// Successful flushes so far, and the length the last one confirmed.
fn flushes(log: &DurableAuditLog<Entry>) -> (usize, u64) {
    let flushed = log.shared.flushed.lock().expect("flushed");
    (flushed.flushes, flushed.through)
}

#[test]
fn one_flush_confirms_every_frame_written_before_it() {
    let path = scratch("group");
    let log = DurableAuditLog::<Entry>::try_open(&path).expect("open");
    let ends: Vec<u64> = (0..3)
        .map(|n| {
            log.write_frame(&Entry { n }, Reservation::None)
                .expect("write")
        })
        .collect();
    assert_eq!(flushes(&log), (0, Entry::MAGIC.len() as u64));

    log.flush_through(ends[0]).expect("flush");
    assert_eq!(flushes(&log), (1, ends[2]));
    // Already confirmed: no second flush.
    log.flush_through(ends[2]).expect("covered");
    assert_eq!(flushes(&log).0, 1);

    log.append(Entry { n: 3 }).expect("append");
    let length = std::fs::metadata(&path).expect("metadata").len();
    assert_eq!(flushes(&log), (2, length));
    drop(log);
    std::fs::remove_file(&path).expect("remove log");
}

#[test]
fn a_failed_flush_fails_every_frame_it_did_not_confirm() {
    let path = scratch("failed");
    let log = DurableAuditLog::<Entry>::try_open(&path).expect("open");
    let first = log
        .write_frame(&Entry { n: 0 }, Reservation::None)
        .expect("write");
    let second = log
        .write_frame(&Entry { n: 1 }, Reservation::None)
        .expect("write");
    log.shared.flushed.lock().expect("flushed").fail_next = true;
    assert_eq!(
        log.flush_through(first),
        Err(DurableAuditError::DurabilityUncertain)
    );
    // The writer is unhealthy now, so the next caller does not flush and
    // report the earlier frames as confirmed.
    assert_eq!(
        log.flush_through(second),
        Err(DurableAuditError::DurabilityUncertain)
    );
    assert_eq!(flushes(&log).0, 0);
    assert_eq!(
        log.append(Entry { n: 2 }),
        Err(DurableAuditError::UnhealthyWriter)
    );
    drop(log);
    std::fs::remove_file(&path).expect("remove log");
}

#[test]
fn every_acknowledged_concurrent_append_was_flushed_and_reopens() {
    let path = scratch("concurrent");
    let log = DurableAuditLog::<Entry>::try_open(&path).expect("open");
    let workers: Vec<_> = (0..8u32)
        .map(|worker| {
            let log = log.clone();
            std::thread::spawn(move || {
                for index in 0..25 {
                    let entry = Entry {
                        n: worker * 25 + index,
                    };
                    let end = log.write_frame(&entry, Reservation::None).expect("write");
                    log.flush_through(end).expect("flush");
                    // Acknowledged only once a flush confirmed this frame.
                    assert!(flushes(&log).1 >= end);
                }
            })
        })
        .collect();
    for worker in workers {
        worker.join().expect("worker");
    }
    let (count, through) = flushes(&log);
    assert!((1..=200).contains(&count));
    assert_eq!(through, std::fs::metadata(&path).expect("metadata").len());
    drop(log);

    let reopened = DurableAuditLog::<Entry>::try_open(&path).expect("reopen");
    let mut numbers: Vec<u32> = reopened
        .entries()
        .expect("entries")
        .into_iter()
        .map(|entry| entry.n)
        .collect();
    numbers.sort_unstable();
    assert_eq!(numbers, (0..200).collect::<Vec<_>>());
    drop(reopened);
    std::fs::remove_file(&path).expect("remove log");
}

#[test]
fn an_append_off_the_worker_lets_a_current_thread_runtime_run_other_tasks() {
    let path = scratch("off-worker");
    let log = DurableAuditLog::<Entry>::try_open(&path).expect("open");
    let ticked = Arc::new(AtomicBool::new(false));
    let (held, holding) = std::sync::mpsc::channel();
    // Holds the writer's lock until another task ran (at most 5 s) and says
    // whether one did meanwhile.
    let holder = {
        let log = log.clone();
        let ticked = Arc::clone(&ticked);
        std::thread::spawn(move || {
            let _state = log.shared.state.lock().expect("state");
            held.send(()).expect("held");
            let deadline = Instant::now() + Duration::from_secs(5);
            while !ticked.load(Ordering::SeqCst) && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(1));
            }
            ticked.load(Ordering::SeqCst)
        })
    };
    holding.recv().expect("lock held");
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    runtime.block_on(async {
        let ticker = {
            let ticked = Arc::clone(&ticked);
            tokio::spawn(async move { ticked.store(true, Ordering::SeqCst) })
        };
        log.append_off_worker(Entry { n: 0 }, Reservation::None)
            .await
            .expect("append");
        ticker.await.expect("ticker");
    });
    assert!(holder.join().expect("holder"));
    assert_eq!(log.entries().expect("entries"), vec![Entry { n: 0 }]);
    drop(log);
    std::fs::remove_file(&path).expect("remove log");
}

#[test]
fn without_a_runtime_the_append_runs_on_the_calling_thread() {
    let path = scratch("no-runtime");
    let log = DurableAuditLog::<Entry>::try_open(&path).expect("open");
    {
        let mut append = std::pin::pin!(log.append_off_worker(Entry { n: 7 }, Reservation::None));
        let mut context = Context::from_waker(Waker::noop());
        assert!(matches!(
            append.as_mut().poll(&mut context),
            Poll::Ready(Ok(()))
        ));
    }
    assert_eq!(log.entries().expect("entries"), vec![Entry { n: 7 }]);
    drop(log);
    std::fs::remove_file(&path).expect("remove log");
}
