//! The report margin a lease leaves after the wall limit, and the opt-in
//! strict margin (13.1). The fixture exercise has a 10-second wall limit and
//! jobs expire at NOW + 300.
use super::*;

async fn submit(f: &Fixture, name: &str) -> JobView {
    f.store
        .submit(&f.policy, &id("alice"), &scope(), submission(name))
        .await
        .unwrap()
}

fn at(f: &Fixture, now: i64) {
    f.clock.0.store(now, Ordering::SeqCst);
}

async fn strict() -> Fixture {
    Fixture::with_config(config(4).strict_lease_margin()).await
}

fn ttl(seconds: u32) -> Submission {
    Submission::new(
        id("short"),
        ExerciseRef::new("sum", "v1").unwrap(),
        RustSource::new(SOURCE).unwrap(),
        seconds,
    )
    .unwrap()
}

#[tokio::test]
async fn by_default_a_lease_near_expiry_reports_its_shorter_margin() {
    let f = Fixture::new(4).await;
    submit(&f, "job-a").await;
    submit(&f, "job-b").await;
    let full = f.store.claim_next().await.unwrap().unwrap();
    assert_eq!(full.expires_at(), NOW + 25);
    assert_eq!(full.report_margin(), 15);
    // Claimed with 16 seconds left: the lease is capped at the job's expiry.
    at(&f, NOW + 284);
    let capped = f.store.claim_next().await.unwrap().unwrap();
    assert_eq!(capped.expires_at(), NOW + 300);
    assert_eq!(capped.report_margin(), 6);
}

#[tokio::test]
async fn by_default_submit_accepts_a_lifetime_above_the_wall_limit_plus_five() {
    let f = Fixture::new(4).await;
    assert_eq!(
        f.store
            .submit(&f.policy, &id("alice"), &scope(), ttl(15))
            .await
            .unwrap_err(),
        LabError::InvalidInput
    );
    let queued = f
        .store
        .submit(&f.policy, &id("alice"), &scope(), ttl(16))
        .await
        .unwrap();
    assert_eq!(queued.expires_at, NOW + 16);
}

#[tokio::test]
async fn a_strict_margin_claims_only_jobs_that_hold_the_whole_lease() {
    let f = strict().await;
    submit(&f, "job-a").await;
    submit(&f, "job-b").await;
    at(&f, NOW + 274);
    let leased = f.store.claim_next().await.unwrap().unwrap();
    assert_eq!(leased.id(), &id("job-a"));
    assert_eq!(leased.expires_at(), NOW + 299);
    assert_eq!(leased.report_margin(), 15);
    at(&f, NOW + 275);
    assert!(f.store.claim_next().await.unwrap().is_none());
    let view = f
        .store
        .get_job(&f.policy, &id("alice"), &scope(), &id("job-b"))
        .await
        .unwrap();
    assert_eq!(view.state, JobState::Expired);
}

#[tokio::test]
async fn a_strict_margin_refuses_lifetimes_that_could_not_hold_the_lease() {
    let f = strict().await;
    assert_eq!(
        f.store
            .submit(&f.policy, &id("alice"), &scope(), ttl(25))
            .await
            .unwrap_err(),
        LabError::InvalidInput
    );
    f.policy.0.store(NOW + 25, Ordering::SeqCst);
    assert_eq!(
        f.store
            .submit(&f.policy, &id("alice"), &scope(), ttl(300))
            .await
            .unwrap_err(),
        LabError::Expired
    );
    f.policy.0.store(NOW + 26, Ordering::SeqCst);
    let queued = f
        .store
        .submit(&f.policy, &id("alice"), &scope(), ttl(26))
        .await
        .unwrap();
    assert_eq!(queued.expires_at, NOW + 26);
}

#[tokio::test]
async fn a_strict_margin_requeues_an_uncertain_attempt_only_with_the_whole_lease() {
    let f = strict().await;
    submit(&f, "job-a").await;
    submit(&f, "job-b").await;
    let a = f.store.claim_next().await.unwrap().unwrap();
    let b = f.store.claim_next().await.unwrap().unwrap();
    let a = f.store.abandon_attempt(&a).await.unwrap();
    let b = f.store.abandon_attempt(&b).await.unwrap();
    at(&f, NOW + 274);
    let retried = f
        .store
        .reconcile_simulation_cleanup(&a, true)
        .await
        .unwrap();
    assert_eq!(retried.state, JobState::Queued);
    at(&f, NOW + 275);
    let expired = f
        .store
        .reconcile_simulation_cleanup(&b, true)
        .await
        .unwrap();
    assert_eq!(expired.state, JobState::Expired);
}
