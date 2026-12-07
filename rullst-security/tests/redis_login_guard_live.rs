#![cfg(feature = "redis-rate-limit")]

use rullst_security::{RedisLoginGuard, RedisLoginGuardMode};
use std::time::Duration;

#[tokio::test]
async fn independent_clients_share_one_atomic_login_jail() {
    let Ok(redis_url) = std::env::var("RULLST_TEST_REDIS_URL") else {
        eprintln!("RULLST_TEST_REDIS_URL is unset; skipping the opt-in live Redis contract");
        return;
    };
    let prefix = format!("rullst:live:login:{}", rand::random::<u64>());
    let identity = "alice@example.com";
    let first = RedisLoginGuard::with_policy(
        &redis_url,
        &prefix,
        3,
        Duration::from_secs(30),
        Duration::from_secs(30),
    )
    .expect("first live Redis login guard");
    let second = RedisLoginGuard::with_policy(
        &redis_url,
        &prefix,
        3,
        Duration::from_secs(30),
        Duration::from_secs(30),
    )
    .expect("second live Redis login guard");
    assert_eq!(first.mode(), RedisLoginGuardMode::Distributed);
    first
        .require_distributed()
        .expect("live Redis must satisfy the distributed startup boundary");

    let attempt_1 = first
        .record_login_failure(identity)
        .await
        .expect("first failure");
    assert_eq!(attempt_1.delay, Duration::ZERO);
    assert!(!attempt_1.jailed);
    assert_eq!(attempt_1.remaining_jail, None);

    let attempt_2 = second
        .record_login_failure(identity)
        .await
        .expect("second failure");
    assert_eq!(attempt_2.delay, Duration::from_secs(1));
    assert!(!attempt_2.jailed);
    assert_eq!(attempt_2.remaining_jail, None);

    let attempt_3 = first
        .record_login_failure(identity)
        .await
        .expect("third failure triggers shared jail");
    assert_eq!(attempt_3.delay, Duration::from_secs(5));
    assert!(attempt_3.jailed);
    let remaining_first = attempt_3.remaining_jail.expect("jail ttl returned");
    assert!(remaining_first > Duration::ZERO && remaining_first <= Duration::from_secs(30));

    assert!(second.is_jailed(identity).await.expect("second is_jailed"));
    let remaining_second = second
        .remaining_jail_time(identity)
        .await
        .expect("second remaining_jail_time")
        .expect("second sees jail");
    assert!(remaining_second > Duration::ZERO && remaining_second <= Duration::from_secs(30));

    let while_jailed = second
        .record_login_failure(identity)
        .await
        .expect("fourth failure while jailed");
    assert_eq!(while_jailed.delay, Duration::from_secs(5));
    assert!(while_jailed.jailed);
    assert!(while_jailed.remaining_jail.is_some());

    second
        .record_login_success(identity)
        .await
        .expect("clear jail on success");
    assert!(!first.is_jailed(identity).await.expect("jail cleared"));
    assert_eq!(
        first
            .remaining_jail_time(identity)
            .await
            .expect("no remaining jail"),
        None
    );

    let restarted = first
        .record_login_failure(identity)
        .await
        .expect("counter resets after success");
    assert_eq!(restarted.delay, Duration::ZERO);
    assert!(!restarted.jailed);

    first
        .record_login_success(identity)
        .await
        .expect("cleanup live test keys");
}
