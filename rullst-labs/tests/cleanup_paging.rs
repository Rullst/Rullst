#![cfg(feature = "sqlite")]
//! Jobs whose teardown cannot be confirmed never hide later ones: a job not
//! fenced yet comes first, and `cleanup_candidates_after` reads every page.
#[allow(dead_code)]
mod support;
use rullst_labs::{sqlite::*, *};
use std::{collections::BTreeSet, sync::atomic::Ordering};
use support::*;

/// Claims `count` jobs `first..first + count`, one second apart.
async fn claim(f: &Fixture, first: u32, count: u32) -> i64 {
    let mut expires = 0;
    for n in first..first + count {
        f.store
            .submit(
                &f.policy,
                &id("alice"),
                &scope(),
                submission(&format!("job-{n:03}")),
            )
            .await
            .unwrap();
        expires = f.store.claim_next().await.unwrap().unwrap().expires_at();
        f.clock.0.fetch_add(1, Ordering::SeqCst);
    }
    expires
}

fn ids(page: &[CleanupJob]) -> Vec<String> {
    page.iter().map(|job| job.id.as_str().to_owned()).collect()
}

async fn state(f: &Fixture, job: &str) -> JobState {
    f.store
        .get_job(&f.policy, &id("alice"), &scope(), &id(job))
        .await
        .unwrap()
        .state
}

#[tokio::test]
async fn a_newly_expired_job_is_fenced_past_a_full_page_of_unconfirmed_ones() {
    let f = Fixture::new(64).await;
    let expired = claim(&f, 0, 32).await;
    f.clock.0.store(expired, Ordering::SeqCst);
    // The controller cannot confirm the teardown of any of them.
    let stuck = f.store.cleanup_candidates(32).await.unwrap();
    assert_eq!(stuck.len(), 32);
    let expired = claim(&f, 32, 1).await;
    f.clock.0.store(expired, Ordering::SeqCst);
    assert_eq!(state(&f, "job-032").await, JobState::Running);
    let next = f.store.cleanup_candidates(32).await.unwrap();
    assert_eq!(next[0].id.as_str(), "job-032");
    assert_eq!(next.len(), 32);
    assert_eq!(ids(&next[1..]), ids(&stuck[..31]));
    assert_ne!(state(&f, "job-032").await, JobState::Running);
    f.store.close().await;
}

#[tokio::test]
async fn pages_after_a_job_reach_every_candidate_once_in_lease_order() {
    let f = Fixture::new(64).await;
    let expired = claim(&f, 0, 40).await;
    f.clock.0.store(expired, Ordering::SeqCst);
    // One is fenced before the walk: the order does not depend on it.
    let first = f.store.cleanup_candidates(1).await.unwrap();
    assert_eq!(ids(&first), ["job-000"]);
    for limit in [1, 7, 32] {
        let mut seen = Vec::new();
        let mut after: Option<CleanupJob> = None;
        loop {
            let page = f
                .store
                .cleanup_candidates_after(after.as_ref(), limit)
                .await
                .unwrap();
            let Some(last) = page.last() else { break };
            assert!(page.len() <= limit as usize);
            seen.extend(ids(&page));
            after = Some(last.clone());
        }
        let expected: Vec<_> = (0..40).map(|n| format!("job-{n:03}")).collect();
        assert_eq!(seen, expected, "{limit}");
    }
    for limit in [0, 33] {
        assert_eq!(
            f.store
                .cleanup_candidates_after(None, limit)
                .await
                .unwrap_err(),
            LabError::InvalidInput
        );
    }
    f.store.close().await;
}

#[tokio::test]
async fn jobs_with_one_lease_end_are_paged_by_their_identity() {
    let f = Fixture::new(8).await;
    for name in ["c", "a", "b"] {
        f.store
            .submit(&f.policy, &id("alice"), &scope(), submission(name))
            .await
            .unwrap();
        f.store.claim_next().await.unwrap().unwrap();
    }
    f.clock.0.fetch_add(300, Ordering::SeqCst);
    let mut seen = BTreeSet::new();
    let mut after = None;
    for expected in ["a", "b", "c"] {
        let page = f
            .store
            .cleanup_candidates_after(after.as_ref(), 1)
            .await
            .unwrap();
        assert_eq!(ids(&page), [expected]);
        assert!(seen.insert(page[0].id.as_str().to_owned()));
        after = page.into_iter().next();
    }
    let end = f.store.cleanup_candidates_after(after.as_ref(), 1).await;
    assert!(end.unwrap().is_empty());
    f.store.close().await;
}

#[tokio::test]
async fn the_documented_walk_reaches_old_and_new_jobs() {
    // 10 jobs stuck for long, then 32 newly lost ones.
    let f = Fixture::new(64).await;
    let expired = claim(&f, 0, 10).await;
    f.clock.0.store(expired, Ordering::SeqCst);
    f.store.cleanup_candidates(32).await.unwrap();
    let expired = claim(&f, 10, 32).await;
    f.clock.0.store(expired, Ordering::SeqCst);
    let first = f.store.cleanup_candidates(32).await.unwrap();
    assert_eq!(first[0].id.as_str(), "job-010");
    // The walk starts with `None`, not with a job of that call.
    let mut seen = BTreeSet::new();
    let mut after = None;
    loop {
        let page = f
            .store
            .cleanup_candidates_after(after.as_ref(), 32)
            .await
            .unwrap();
        let Some(last) = page.last() else { break };
        after = Some(last.clone());
        seen.extend(ids(&page));
    }
    assert_eq!(seen.len(), 42);
    f.store.close().await;
}
