//! The login-challenge store contract shared by every SQL backend.
//!
//! Each caller passes a pool to an empty database (no challenge table).

use rullst_connect::challenge::{
    ChallengeDatabase, ChallengeError, ChallengeId, ChallengeStore, LoginChallenge, ReturnPath,
    SqlChallengeStore,
};
use std::sync::Arc;
use std::time::Duration;

pub mod cancelled_begin;

const STATE: &str = "s1234567890123456789012345678901";
const NONCE: &str = "n1234567890123456789012345678901";
const VERIFIER: &str = "v123456789012345678901234567890123456789012";
const NOW: u64 = 1_800_000_000;

fn challenge(created_at: u64, expires_at: u64) -> LoginChallenge {
    LoginChallenge::new(
        "google",
        STATE,
        Some(NONCE.to_string()),
        VERIFIER,
        Some(ReturnPath::parse("/courses/7?tab=lessons").unwrap()),
        created_at,
        expires_at,
    )
    .unwrap()
}

#[allow(dead_code)] // Only the MySQL and MariaDB contracts use it.
pub fn live_challenge() -> LoginChallenge {
    challenge(NOW, NOW + 600)
}

pub async fn exercise<DB: ChallengeDatabase>(pool: sqlx::Pool<DB>) {
    for limit in [0, 1_000_001] {
        assert_eq!(
            SqlChallengeStore::open(pool.clone(), limit)
                .await
                .unwrap_err(),
            ChallengeError::Invalid("entry limit")
        );
    }
    let store = SqlChallengeStore::open(pool.clone(), 3).await.unwrap();
    // Opening again finds the existing table and index.
    let again = SqlChallengeStore::open(pool.clone(), 3).await.unwrap();
    assert_eq!(store.count().await.unwrap(), 0);
    assert_eq!(
        format!("{store:?}"),
        "SqlChallengeStore { database: \"[REDACTED]\", max_entries: 3, replaces_oldest: false }"
    );

    // Round trip of every field, then a replay finds nothing.
    let stored = challenge(NOW, NOW + 600);
    let id = store.save(&stored).await.unwrap();
    assert_eq!(again.count().await.unwrap(), 1);
    assert_eq!(again.take(&id, NOW + 599).await.unwrap(), stored);
    assert_eq!(store.take(&id, NOW).await, Err(ChallengeError::NotFound));

    // An OAuth challenge without nonce or return path round-trips too.
    let plain = LoginChallenge::new("github", STATE, None, VERIFIER, None, NOW, NOW + 1).unwrap();
    let id = store.save(&plain).await.unwrap();
    assert_eq!(store.remove(&id).await.unwrap(), Some(plain));
    assert_eq!(store.remove(&id).await.unwrap(), None);

    // Expiry consumes the row; unknown ids find nothing.
    let id = store.save(&challenge(NOW, NOW + 60)).await.unwrap();
    assert_eq!(
        store.take(&id, NOW + 60).await,
        Err(ChallengeError::Expired)
    );
    assert_eq!(store.take(&id, NOW).await, Err(ChallengeError::NotFound));
    assert_eq!(
        store.take(&ChallengeId::generate(), NOW).await,
        Err(ChallengeError::NotFound)
    );
    assert_eq!(store.count().await.unwrap(), 0);

    // At its limit a save first drops expired rows, then refuses.
    let early = store.save(&challenge(NOW, NOW + 10)).await.unwrap();
    let live = store.save(&challenge(NOW, NOW + 600)).await.unwrap();
    store.save(&challenge(NOW, NOW + 600)).await.unwrap();
    assert_eq!(
        store.save(&challenge(NOW + 9, NOW + 600)).await,
        Err(ChallengeError::CapacityExceeded)
    );
    let replacement = store.save(&challenge(NOW + 10, NOW + 600)).await.unwrap();
    assert_eq!(store.count().await.unwrap(), 3);
    assert_eq!(store.remove(&early).await.unwrap(), None);
    // A larger limit on another handle shares the same rows.
    let wider = SqlChallengeStore::open(pool.clone(), 4).await.unwrap();
    wider.save(&challenge(NOW, NOW + 600)).await.unwrap();
    assert_eq!(wider.count().await.unwrap(), 4);

    replacing_ends_the_first_to_expire(pool.clone()).await;

    // Purging is bounded and keeps live rows.
    let purge = SqlChallengeStore::open(pool.clone(), 1_000_000)
        .await
        .unwrap();
    for offset in 0..3 {
        purge
            .save(&challenge(NOW + offset, NOW + 20 + offset))
            .await
            .unwrap();
    }
    assert_eq!(purge.purge_expired(NOW + 21, 10).await, Ok(2));
    assert_eq!(purge.purge_expired(NOW + 30, 0).await, Ok(0));
    assert_eq!(purge.purge_expired(NOW + 30, 1).await, Ok(1));
    assert_eq!(purge.purge_expired(NOW + 30, 1).await, Ok(0));
    assert_eq!(purge.count().await.unwrap(), 4);
    assert!(purge.take(&live, NOW + 30).await.is_ok());
    assert!(purge.take(&replacement, NOW + 30).await.is_ok());
    // A `now` beyond the signed column range purges everything expired.
    assert_eq!(purge.purge_expired(u64::MAX, 10).await, Ok(2));
    assert_eq!(purge.count().await.unwrap(), 0);

    concurrent_takes_have_one_winner(purge).await;
    a_full_store_serves_every_concurrent_save(pool.clone()).await;
    the_next_save_returns_to_the_limit_after_a_burst(pool).await;
}

/// Saves that start together one row below the limit pass it by less than the
/// connections they use, and the next save removes the whole surplus.
async fn the_next_save_returns_to_the_limit_after_a_burst<DB: ChallengeDatabase>(
    pool: sqlx::Pool<DB>,
) {
    // The square of the pool's eight connections: with a smaller limit
    // PostgreSQL can hold more while saves are running.
    const LIMIT: u32 = 64;
    let connections = pool.options().get_max_connections();
    assert!(LIMIT >= connections * connections);
    let most = LIMIT + connections - 1;
    let store = SqlChallengeStore::open(pool.clone(), LIMIT)
        .await
        .unwrap()
        .replace_oldest_when_full();
    // Its own connection, so that it counts while the burst holds the others.
    let watch = sqlx::pool::PoolOptions::<DB>::new()
        .max_connections(1)
        .connect_with((*pool.connect_options()).clone())
        .await
        .unwrap();
    let watcher = SqlChallengeStore::open(watch.clone(), LIMIT).await.unwrap();
    for round in 0..20 {
        while store.count().await.unwrap() < u64::from(LIMIT) {
            store.save(&challenge(NOW, NOW + 100)).await.unwrap();
        }
        let newest = store.save(&challenge(NOW, NOW + 400)).await.unwrap();
        assert!(store.take(&newest, NOW).await.is_ok());

        let mut saves = tokio::task::JoinSet::new();
        for _ in 0..connections * 2 {
            let store = store.clone();
            saves.spawn(async move { store.save(&challenge(NOW, NOW + 200)).await });
        }
        let mut seen = 0;
        while !saves.is_empty() {
            seen = seen.max(watcher.count().await.unwrap());
            while let Some(save) = saves.try_join_next() {
                save.unwrap().unwrap();
            }
        }
        let left = store.count().await.unwrap();
        assert!(
            seen.max(left) <= u64::from(most),
            "round {round}: {seen}, {left}"
        );
        store.save(&challenge(NOW, NOW + 400)).await.unwrap();
        let limit = u64::from(LIMIT);
        assert_eq!(
            store.count().await.unwrap(),
            limit.min(left + 1),
            "round {round}"
        );
    }
    watch.close().await;

    // The largest surplus, whether a burst reached it above or not.
    let wider = SqlChallengeStore::open(pool, most).await.unwrap();
    while store.count().await.unwrap() < u64::from(most) {
        wider.save(&challenge(NOW, NOW + 300)).await.unwrap();
    }
    store.save(&challenge(NOW, NOW + 400)).await.unwrap();
    assert_eq!(store.count().await.unwrap(), u64::from(LIMIT));
    assert_eq!(store.purge_expired(NOW + 600, 100).await, Ok(64));
}

/// Saves that make room at the same time, while the oldest challenge is
/// consumed: none fails, and nothing is consumed twice.
async fn a_full_store_serves_every_concurrent_save<DB: ChallengeDatabase>(pool: sqlx::Pool<DB>) {
    const LIMIT: u32 = 5;
    let store = SqlChallengeStore::open(pool, LIMIT)
        .await
        .unwrap()
        .replace_oldest_when_full();
    for round in 0..20 {
        let oldest = store.save(&challenge(NOW, NOW + 100)).await.unwrap();
        for offset in 1..u64::from(LIMIT) {
            let live = challenge(NOW, NOW + 100 + offset);
            store.save(&live).await.unwrap();
        }
        let saves: Vec<_> = (0..24)
            .map(|offset| {
                let store = store.clone();
                tokio::spawn(async move { store.save(&challenge(NOW, NOW + 300 + offset)).await })
            })
            .collect();
        let takes: Vec<_> = (0..4)
            .map(|_| {
                let (store, oldest) = (store.clone(), oldest.clone());
                tokio::spawn(async move { store.take(&oldest, NOW).await })
            })
            .collect();
        for save in saves {
            save.await.unwrap().unwrap();
        }
        let mut winners = 0;
        for take in takes {
            match take.await.unwrap() {
                Ok(_) => winners += 1,
                Err(error) => assert_eq!(error, ChallengeError::NotFound, "round {round}"),
            }
        }
        assert!(winners <= 1, "round {round}: {winners}");
        // Saves that found room after the take can pass the limit together, as
        // documented; the next one brings the table back to it.
        store.save(&challenge(NOW, NOW + 400)).await.unwrap();
        let entries = store.count().await.unwrap();
        assert!((1..=u64::from(LIMIT)).contains(&entries), "{entries}");
        assert_eq!(store.purge_expired(NOW + 600, 100).await, Ok(entries));
    }
}

/// Leaves the table as it found it: with four rows that expire at
/// `NOW + 600`.
async fn replacing_ends_the_first_to_expire<DB: ChallengeDatabase>(pool: sqlx::Pool<DB>) {
    let refusing = SqlChallengeStore::open(pool.clone(), 6).await.unwrap();
    let replacing = refusing.clone().replace_oldest_when_full();
    let first = replacing.save(&challenge(NOW, NOW + 100)).await.unwrap();
    let second = replacing.save(&challenge(NOW, NOW + 200)).await.unwrap();
    // The handle without the option still refuses.
    assert_eq!(
        refusing.save(&challenge(NOW, NOW + 600)).await,
        Err(ChallengeError::CapacityExceeded)
    );
    let third = replacing.save(&challenge(NOW, NOW + 300)).await.unwrap();
    assert_eq!(replacing.count().await.unwrap(), 6);
    assert_eq!(
        replacing.take(&first, NOW).await,
        Err(ChallengeError::NotFound)
    );
    let first = replacing.save(&challenge(NOW, NOW + 90)).await.unwrap();
    // An expired row goes before a live one.
    let fourth = replacing
        .save(&challenge(NOW + 90, NOW + 400))
        .await
        .unwrap();
    assert_eq!(replacing.count().await.unwrap(), 6);
    assert_eq!(replacing.remove(&first).await.unwrap(), None);
    // A smaller limit catches up with the rows beyond it.
    let smaller = SqlChallengeStore::open(pool, 5)
        .await
        .unwrap()
        .replace_oldest_when_full();
    let fifth = smaller.save(&challenge(NOW, NOW + 350)).await.unwrap();
    assert_eq!(smaller.count().await.unwrap(), 5);
    for gone in [&second, &third, &fourth] {
        assert_eq!(smaller.remove(gone).await.unwrap(), None);
    }
    assert!(smaller.take(&fifth, NOW).await.is_ok());
    assert_eq!(smaller.count().await.unwrap(), 4);
}

/// A save or a take dropped at any point returns its connection outside a
/// transaction. Call it after [`exercise`], which leaves the table empty.
pub async fn exercise_dropped_operations<DB>(pool: sqlx::Pool<DB>, server: cancelled_begin::Server)
where
    DB: ChallengeDatabase,
    for<'c> &'c mut DB::Connection: sqlx::Executor<'c, Database = DB>,
{
    let store = SqlChallengeStore::open(pool.clone(), 1_000_000)
        .await
        .unwrap();
    let stored = challenge(NOW, NOW + 600);
    cancelled_begin::assert_dropping_leaves_no_transaction(
        &pool,
        server,
        "saving a challenge",
        |_| store.save(&stored),
    )
    .await
    .expect("the first save");

    let mut ids = Vec::new();
    for _ in 0..cancelled_begin::RUNS {
        ids.push(store.save(&stored).await.unwrap());
    }
    cancelled_begin::assert_dropping_leaves_no_transaction(
        &pool,
        server,
        "taking a challenge",
        |run| store.take(&ids[run], NOW),
    )
    .await
    .expect("the first take");

    // The pool still serves the store, and a dropped take consumed its
    // challenge or left it whole.
    let id = store.save(&stored).await.unwrap();
    assert_eq!(store.take(&id, NOW).await.unwrap(), stored);
    for id in &ids {
        match store.take(id, NOW).await {
            Ok(challenge) => assert_eq!(challenge, stored),
            Err(error) => assert_eq!(error, ChallengeError::NotFound),
        }
    }
}

async fn concurrent_takes_have_one_winner<DB: ChallengeDatabase>(store: SqlChallengeStore<DB>) {
    let store = Arc::new(store);
    for round in 0..4 {
        let id = store.save(&challenge(NOW, NOW + 600)).await.unwrap();
        let mut tasks = Vec::new();
        for _ in 0..8 {
            let store = Arc::clone(&store);
            let id = id.clone();
            tasks.push(tokio::spawn(async move {
                tokio::time::timeout(Duration::from_secs(30), store.take(&id, NOW)).await
            }));
        }
        let mut winners = 0;
        for task in tasks {
            match task.await.unwrap().expect("bounded take") {
                Ok(_) => winners += 1,
                Err(error) => assert_eq!(error, ChallengeError::NotFound, "round {round}"),
            }
        }
        assert_eq!(winners, 1, "round {round}");
    }
    assert_eq!(store.count().await.unwrap(), 0);
}
