//! Admission before verification, identity bounds and connection replacement
//! of the Redis login guard.

use super::tests::{FakeRedis, SILENCE};
use super::*;
use crate::telemetry::SecurityStore;
use std::sync::atomic::{AtomicUsize, Ordering};

const ADMITTED_FIRST: &[u8] = b"*3\r\n:0\r\n:1\r\n:0\r\n";

#[tokio::test]
async fn distributed_admission_maps_every_script_status() {
    let redis = FakeRedis::start_with(&[
        ADMITTED_FIRST,
        // Second attempt of the window.
        b"*3\r\n:0\r\n:2\r\n:0\r\n",
        // Third attempt reaches the limit and creates the jail.
        b"*3\r\n:1\r\n:3\r\n:120000\r\n",
        // The jail existed before this attempt.
        b"*3\r\n:2\r\n:0\r\n:90000\r\n",
        // Replies outside the protocol.
        b"*3\r\n:2\r\n:0\r\n:0\r\n",
        b"*3\r\n:9\r\n:0\r\n:0\r\n",
    ])
    .await;
    let guard = redis.guard();
    let identity = format!("dave-{}@example.com", rand::random::<u64>());
    let bans = || SecurityStore::global().snapshot().login_jail_bans;

    assert_eq!(
        guard.try_begin_attempt(&identity).await,
        Ok(LoginAttempt::Admitted {
            failure_delay: Duration::ZERO
        })
    );
    assert_eq!(
        guard.try_begin_attempt(&identity).await,
        Ok(LoginAttempt::Admitted {
            failure_delay: Duration::from_secs(1)
        })
    );
    let before = bans();
    assert_eq!(
        guard.try_begin_attempt(&identity).await,
        Ok(LoginAttempt::Admitted {
            failure_delay: Duration::from_secs(5)
        })
    );
    assert!(bans() > before, "the new jail is counted in telemetry");
    for event in SecurityStore::global().live_events() {
        assert!(!event.details.contains("dave-"), "{event:?}");
    }
    assert_eq!(
        guard.try_begin_attempt(&identity).await,
        Ok(LoginAttempt::Jailed {
            remaining: Duration::from_secs(90)
        })
    );
    for _ in 0..2 {
        assert_eq!(
            guard.try_begin_attempt(&identity).await,
            Err(LoginGuardError::InvalidBackendResponse)
        );
    }
    assert_eq!(redis.accepted(), 1);

    // Admission runs the counting script with the policy of the guard.
    let recorded = redis.commands.lock().unwrap();
    let (fail_key, jail_key) = guard.redis_keys(&identity);
    assert_eq!(recorded.len(), 6);
    for command in recorded.iter() {
        assert_eq!(command[0], "EVAL");
        assert_eq!(
            command[2..],
            ["2", &fail_key, &jail_key, "3", "60000", "120000"]
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_parallel_burst_is_admitted_up_to_the_limit() {
    let guard = RedisLoginGuard::new("mock_login", "rullst:auth").unwrap();
    let barrier = Arc::new(tokio::sync::Barrier::new(50));
    let admitted = Arc::new(AtomicUsize::new(0));
    let mut tasks = Vec::new();
    for _ in 0..50 {
        let (guard, barrier, admitted) = (guard.clone(), barrier.clone(), admitted.clone());
        tasks.push(tokio::spawn(async move {
            barrier.wait().await;
            match guard.try_begin_attempt("burst@example.com").await.unwrap() {
                LoginAttempt::Admitted { .. } => {
                    admitted.fetch_add(1, Ordering::SeqCst);
                    // The password verification, which fails.
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
                LoginAttempt::Jailed { remaining, .. } => {
                    assert!(remaining <= Duration::from_secs(900));
                }
            }
        }));
    }
    for task in tasks {
        task.await.unwrap();
    }
    assert_eq!(admitted.load(Ordering::SeqCst), 5);
    assert!(guard.is_jailed("burst@example.com").await.unwrap());

    // A successful login clears the counter and the jail.
    guard
        .record_login_success("burst@example.com")
        .await
        .unwrap();
    assert_eq!(
        guard.try_begin_attempt("burst@example.com").await,
        Ok(LoginAttempt::Admitted {
            failure_delay: Duration::ZERO
        })
    );
}

#[tokio::test]
async fn identities_are_trimmed_and_then_bounded_in_every_method() {
    let guard = RedisLoginGuard::new("mock_login", "rullst:auth").unwrap();
    for bad in [
        String::new(),
        "   ".to_owned(),
        "x".repeat(1_025),
        format!(" {} ", "x".repeat(1_025)),
    ] {
        let invalid = Some(LoginGuardError::InvalidIdentity);
        assert_eq!(guard.try_begin_attempt(&bad).await.err(), invalid);
        assert_eq!(guard.record_login_failure(&bad).await.err(), invalid);
        assert_eq!(guard.is_jailed(&bad).await.err(), invalid);
        assert_eq!(guard.remaining_jail_time(&bad).await.err(), invalid);
        assert_eq!(guard.record_login_success(&bad).await.err(), invalid);
    }

    // The limit applies to the trimmed identity.
    for good in [
        "k".to_owned(),
        "k".repeat(1_024),
        format!("  {}\t\n", "k".repeat(1_024)),
    ] {
        assert!(!guard.is_jailed(&good).await.unwrap());
        assert!(!guard.record_login_failure(&good).await.unwrap().jailed);
        guard.record_login_success(&good).await.unwrap();
    }
    assert_eq!(
        LoginGuardError::InvalidIdentity.to_string(),
        "login-guard identity is empty or longer than 1,024 bytes"
    );
}

#[tokio::test]
async fn padding_does_not_change_the_identity() {
    let guard = RedisLoginGuard::with_policy(
        "mock_login",
        "rullst:auth",
        2,
        Duration::from_secs(60),
        Duration::from_secs(60),
    )
    .unwrap();
    assert!(!guard.record_login_failure(" erin ").await.unwrap().jailed);
    assert!(guard.record_login_failure("erin").await.unwrap().jailed);
    assert!(guard.is_jailed("\terin\n").await.unwrap());
}

#[tokio::test]
async fn a_connection_that_stops_answering_is_replaced() {
    let redis = FakeRedis::start_with(&[SILENCE, b":-2\r\n"]).await;
    let guard = redis.guard();
    // No reply: the client gives up after its response timeout.
    assert!(matches!(
        guard.is_jailed("alice@example.com").await,
        Err(LoginGuardError::Backend(_))
    ));
    assert_eq!(redis.accepted(), 1);
    assert_eq!(guard.is_jailed("alice@example.com").await, Ok(false));
    assert_eq!(redis.accepted(), 2);
}

#[tokio::test]
async fn a_read_only_reply_replaces_the_connection() {
    // A primary demoted to replica keeps its clients and refuses writes.
    let redis = FakeRedis::start_with(&[
        b"-READONLY You can't write against a read only replica.\r\n",
        ADMITTED_FIRST,
        // Any other error reply keeps the connection.
        b"-ERR unknown command\r\n",
        b":1\r\n",
    ])
    .await;
    let guard = redis.guard();
    assert!(matches!(
        guard.try_begin_attempt("alice@example.com").await,
        Err(LoginGuardError::Backend(_))
    ));
    assert_eq!(redis.accepted(), 1);
    assert_eq!(
        guard.try_begin_attempt("alice@example.com").await,
        Ok(LoginAttempt::Admitted {
            failure_delay: Duration::ZERO
        })
    );
    assert_eq!(redis.accepted(), 2);

    assert!(matches!(
        guard.record_login_success("alice@example.com").await,
        Err(LoginGuardError::Backend(_))
    ));
    guard
        .record_login_success("alice@example.com")
        .await
        .unwrap();
    assert_eq!(redis.accepted(), 2);
}
