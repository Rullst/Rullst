//! Many quota calls at once on one billing subject.
//!
//! InnoDB rolls back one of the transactions that wait for each other (error
//! 1213), and MariaDB since 11.6.2 also refuses a row changed after the
//! transaction's snapshot (error 1020). None of that may reach the caller,
//! and every total stays exact.

use rullst_capital::{
    BillingSubject, QuotaError, QuotaGrant, QuotaRequest, QuotaStore as _, SqlQuotaBackend,
    SqlQuotaStore,
};
use rullst_orm::sqlx::AnyPool;
use rullst_orm::sqlx::any::{AnyPoolOptions, install_default_drivers};
use tokio::task::JoinSet;

pub const CALLS: usize = 16;
const ROUNDS: usize = 20;
/// Units each round may grant: fewer than there are calls.
const LIMIT: u64 = 10;

/// One connection for each call, so they all reach the server at once.
pub async fn wide_pool(database_url: &str) -> AnyPool {
    install_default_drivers();
    AnyPoolOptions::new()
        .max_connections(CALLS as u32)
        .connect(database_url)
        .await
        .expect("contention pool")
}

/// Runs the calls at once and returns their results.
pub async fn at_once<T: Send + 'static, F>(calls: impl IntoIterator<Item = F>) -> Vec<T>
where
    F: Future<Output = T> + Send + 'static,
{
    let mut tasks: JoinSet<T> = calls.into_iter().collect();
    let mut results = Vec::new();
    while let Some(result) = tasks.join_next().await {
        results.push(result.expect("contention task"));
    }
    results
}

fn request(subject: &BillingSubject, key: String) -> QuotaRequest {
    QuotaRequest::try_new(subject.clone(), "seats", key, 1, LIMIT).expect("request")
}

/// The calls that failed for storage, by operation.
#[derive(Debug, Default, PartialEq, Eq)]
struct Refused {
    reserve: usize,
    release: usize,
}

pub async fn exercise_quota(database_url: &str, backend: SqlQuotaBackend) {
    let store = SqlQuotaStore::from_pool(wide_pool(database_url).await, backend);
    store.prepare_schema().await.expect("quota schema");
    let mut refused = Refused::default();
    for round in 0..ROUNDS {
        let subject =
            BillingSubject::try_new("workspace", format!("contention-{round}")).expect("subject");
        let calls = (0..CALLS).map(|call| {
            let (store, request) = (store.clone(), request(&subject, format!("key-{call}")));
            async move { store.reserve(&request).await }
        });
        let mut grants: Vec<QuotaGrant> = Vec::new();
        let mut over_limit = 0;
        for result in at_once(calls).await {
            match result {
                Ok(grant) => {
                    assert!(!grant.is_replay(), "round {round}");
                    grants.push(grant);
                }
                Err(QuotaError::LimitExceeded { used, .. }) => {
                    assert_eq!(used, LIMIT, "round {round}");
                    over_limit += 1;
                }
                Err(QuotaError::StorageUnavailable) => refused.reserve += 1,
                Err(error) => panic!("round {round}: {error}"),
            }
        }
        // Whatever was refused, no unit is granted twice or lost.
        let granted = grants.len() as u64;
        assert_eq!(store.usage(&subject, "seats").await, Ok(granted));
        let mut after: Vec<u64> = grants.iter().map(QuotaGrant::used_after).collect();
        after.sort_unstable();
        assert_eq!(after, (1..=granted).collect::<Vec<_>>(), "round {round}");
        if refused == Refused::default() {
            assert_eq!((granted, over_limit), (LIMIT, CALLS - LIMIT as usize));
        }

        // Each grant is released by two calls, while others reserve again.
        let releases: Vec<_> = grants.iter().flat_map(|grant| [grant, grant]).collect();
        let releases = releases.into_iter().map(|grant| {
            let (store, grant) = (store.clone(), grant.clone());
            async move { store.release(&grant).await }
        });
        let mut released = 0;
        for result in at_once(releases).await {
            match result {
                Ok(true) => released += 1,
                Ok(false) => {}
                Err(QuotaError::StorageUnavailable) => refused.release += 1,
                Err(error) => panic!("round {round}: {error}"),
            }
        }
        assert_eq!(
            store.usage(&subject, "seats").await,
            Ok(granted - released),
            "round {round}"
        );
        if refused == Refused::default() {
            assert_eq!(released, granted, "round {round}");
        }
    }

    // One event key: one grant, the others replay it.
    let subject = BillingSubject::try_new("workspace", "contention-replay").expect("subject");
    for round in 0..ROUNDS {
        let calls = (0..CALLS).map(|_| {
            let (store, request) = (store.clone(), request(&subject, format!("same-{round}")));
            async move { store.reserve(&request).await }
        });
        let mut fresh = Vec::new();
        for result in at_once(calls).await {
            match result {
                Ok(grant) if grant.is_replay() => assert_eq!(grant.used_after(), 1),
                Ok(grant) => fresh.push(grant),
                Err(QuotaError::StorageUnavailable) => refused.reserve += 1,
                Err(error) => panic!("round {round}: {error}"),
            }
        }
        assert_eq!(fresh.len(), 1, "round {round}");
        assert_eq!(store.usage(&subject, "seats").await, Ok(1));
        assert_eq!(store.release(&fresh[0]).await, Ok(true));
    }

    // Reservations and releases of one counter at the same time.
    let subject = BillingSubject::try_new("workspace", "contention-mixed").expect("subject");
    for round in 0..ROUNDS {
        let calls = (0..CALLS).map(|call| {
            let store = store.clone();
            let request =
                QuotaRequest::try_new(subject.clone(), "seats", format!("{round}-{call}"), 1, 100)
                    .expect("request");
            async move {
                let grant = store
                    .reserve(&request)
                    .await
                    .map_err(|error| ("reserve", error))?;
                let released = store.release(&grant).await;
                released.map_err(|error| ("release", error))
            }
        });
        for result in at_once(calls).await {
            match result {
                Ok(released) => assert!(released, "round {round}"),
                Err(("reserve", QuotaError::StorageUnavailable)) => refused.reserve += 1,
                Err((_, QuotaError::StorageUnavailable)) => refused.release += 1,
                Err((operation, error)) => panic!("round {round}, {operation}: {error}"),
            }
        }
    }
    let left = store.usage(&subject, "seats").await;
    assert_eq!(refused, Refused::default(), "refused calls");
    assert_eq!(left, Ok(0));
    store.pool().close().await;
}
