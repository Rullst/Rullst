use super::redis_support::*;
use rullst_messaging::*;
use std::time::Duration;

#[tokio::test]
#[ignore = "requires the owned disposable Redis fixture"]
async fn missing_state_and_partial_mutations_fail_closed() {
    let namespace = unique("corruption");
    let config = configuration(&namespace);
    let broker = RedisBroker::provision(config.clone()).await.unwrap();
    broker
        .subscribe(subscription("orders", "one", StartPosition::Earliest))
        .await
        .unwrap();
    broker
        .subscribe(subscription("orders", "two", StartPosition::Earliest))
        .await
        .unwrap();
    let mut connection = raw().await;
    let base = prefix(&namespace);
    let topic_hash = digest(b"orders");
    let mut groups: Vec<String> = redis::cmd("SMEMBERS")
        .arg(format!("{base}groups:{topic_hash}"))
        .query_async(&mut connection)
        .await
        .unwrap();
    assert_eq!(groups.len(), 2);
    groups.sort();
    // The topic index is written after the log and the groups, and not read
    // before, so its wrong type proves that real mutations preceded the failure.
    let _: () = redis::cmd("SET")
        .arg(format!("{base}topic:{topic_hash}"))
        .arg("wrong-type")
        .query_async(&mut connection)
        .await
        .unwrap();
    assert!(matches!(
        broker.publish(publication("orders", "partial")).await,
        Err(MessagingError::CorruptStorage { .. })
    ));
    let dirty: String = redis::cmd("HGET")
        .arg(format!("{base}meta"))
        .arg("dirty")
        .query_async(&mut connection)
        .await
        .unwrap();
    assert_eq!(dirty, "1");
    let partial: usize = redis::cmd("ZCARD")
        .arg(format!("{base}ready:{}", groups[0]))
        .query_async(&mut connection)
        .await
        .unwrap();
    assert_eq!(partial, 1, "one write really preceded the failure");
    assert!(matches!(
        broker.publish(publication("orders", "partial")).await,
        Err(MessagingError::CorruptStorage { .. })
    ));
    assert!(matches!(
        RedisBroker::connect(config.clone()).await,
        Err(MessagingError::CorruptStorage { .. })
    ));
    assert!(matches!(
        RedisBroker::provision(config).await,
        Err(MessagingError::CorruptStorage { .. })
    ));

    let namespace = unique("lost");
    let config = configuration(&namespace);
    let broker = RedisBroker::provision(config.clone()).await.unwrap();
    let _: usize = redis::cmd("DEL")
        .arg(format!("{}meta", prefix(&namespace)))
        .query_async(&mut connection)
        .await
        .unwrap();
    assert!(matches!(
        broker.publish(publication("orders", "no-recreate")).await,
        Err(MessagingError::CorruptStorage { .. })
    ));
    assert!(matches!(
        RedisBroker::connect(config.clone()).await,
        Err(MessagingError::CorruptStorage { .. })
    ));
    assert!(matches!(
        RedisBroker::provision(config).await,
        Err(MessagingError::CorruptStorage { .. })
    ));
}

#[tokio::test]
#[ignore = "requires the owned disposable Redis fixture"]
async fn wrong_credentials_timeout_and_clock_regression_never_fall_back() {
    let namespace = unique("faults");
    let config = configuration(&namespace);
    let broker = RedisBroker::provision(config.clone()).await.unwrap();
    let wrong = RedisBrokerConfig::try_new(
        config.broker().clone(),
        "fixture-generation",
        endpoint(),
        "default",
        uuid::Uuid::new_v4().simple().to_string(),
    )
    .unwrap()
    .allow_loopback_for_tests()
    .unwrap();
    assert!(matches!(
        RedisBroker::connect(wrong).await,
        Err(MessagingError::StorageUnavailable { .. })
    ));
    let plain = RedisBrokerConfig::try_new(
        config.broker().clone(),
        "fixture-generation",
        endpoint(),
        "default",
        password(),
    )
    .unwrap();
    assert!(RedisBroker::connect(plain).await.is_err());
    let mut connection = raw().await;
    let _: () = redis::cmd("HSET")
        .arg(format!("{}meta", prefix(&namespace)))
        .arg("clock")
        .arg("8000000000000000")
        .query_async(&mut connection)
        .await
        .unwrap();
    assert_eq!(
        broker.publish(publication("orders", "clock")).await,
        Err(MessagingError::ClockOutOfRange)
    );
    let _: () = redis::cmd("HSET")
        .arg(format!("{}meta", prefix(&namespace)))
        .arg("clock")
        .arg("0")
        .query_async(&mut connection)
        .await
        .unwrap();
    let bounded = RedisBroker::connect(config.with_timeout(Duration::from_millis(100)).unwrap())
        .await
        .unwrap();
    let _: () = redis::cmd("CLIENT")
        .arg("PAUSE")
        .arg(350)
        .arg("ALL")
        .query_async(&mut connection)
        .await
        .unwrap();
    let started = std::time::Instant::now();
    assert!(matches!(
        bounded.publish(publication("orders", "ambiguous")).await,
        Err(MessagingError::StorageUnavailable { .. })
    ));
    assert!(started.elapsed() < Duration::from_secs(1));
    tokio::time::sleep(Duration::from_millis(400)).await;
    // Either the first command committed or it did not. Replay converges to one
    // message; a timeout never promises rollback or activates the mock backend.
    let first = broker
        .publish(publication("orders", "ambiguous"))
        .await
        .unwrap();
    let second = broker
        .publish(publication("orders", "ambiguous"))
        .await
        .unwrap();
    assert_eq!(first.id(), second.id());
    assert!(second.is_duplicate());
    assert!(!bounded.is_mock());
}

/// A command the user may not run leaves a namespace usable unless part of
/// an operation was already written.
#[tokio::test]
#[ignore = "requires the owned disposable Redis fixture"]
async fn a_denied_command_quarantines_only_after_a_partial_change() {
    let namespace = unique("denied");
    let config = configuration(&namespace);
    let broker = RedisBroker::provision(config.clone()).await.unwrap();
    broker
        .subscribe(subscription("orders", "one", StartPosition::Earliest))
        .await
        .unwrap();
    let mut connection = raw().await;
    let user = format!("limited-{}", uuid::Uuid::new_v4().simple());
    let acl = |rule: &str| {
        let mut command = redis::cmd("ACL");
        command.arg("SETUSER").arg(&user).arg("on");
        command.arg(format!(">{}", password())).arg("~*");
        command.arg("+@all").arg(rule).to_owned()
    };
    let limited = RedisBrokerConfig::try_new(
        config.broker().clone(),
        "fixture-generation",
        endpoint(),
        &user,
        password(),
    )
    .unwrap()
    .allow_loopback_for_tests()
    .unwrap();
    let _: () = acl("+time").query_async(&mut connection).await.unwrap();
    let limited = RedisBroker::connect(limited).await.unwrap();
    // The last three are refused after the first checks: a read, the first
    // write of a publication, and the first write of a delivery.
    for (denied, key) in [
        ("time", "first"),
        ("hget", "second"),
        ("smembers", "third"),
        ("xadd", "fourth"),
    ] {
        let rule = format!("-{denied}");
        let _: () = acl(&rule).query_async(&mut connection).await.unwrap();
        assert!(
            matches!(
                limited.publish(publication("orders", key)).await,
                Err(MessagingError::StorageUnavailable { .. })
            ),
            "{denied}"
        );
        let _: () = acl("+@all").query_async(&mut connection).await.unwrap();
        assert_eq!(marker(&mut connection, &namespace).await, "0", "{denied}");
        assert!(limited.publish(publication("orders", key)).await.is_ok());
    }
    let claim = || limited.receive(receive("orders", "one", "worker", 10));
    for denied in ["xrange", "hexists"] {
        let rule = format!("-{denied}");
        let _: () = acl(&rule).query_async(&mut connection).await.unwrap();
        assert!(
            matches!(
                claim().await,
                Err(MessagingError::StorageUnavailable { .. })
            ),
            "{denied}"
        );
        assert_eq!(marker(&mut connection, &namespace).await, "0", "{denied}");
        let _: () = acl("+@all").query_async(&mut connection).await.unwrap();
    }
    assert_eq!(claim().await.unwrap().len(), 4);

    // Refused after the publication wrote its log entry: partial, so it stays
    // quarantined.
    let _: () = acl("-zadd").query_async(&mut connection).await.unwrap();
    assert!(matches!(
        limited.publish(publication("orders", "partial")).await,
        Err(MessagingError::CorruptStorage { .. })
    ));
    assert_eq!(marker(&mut connection, &namespace).await, "1");
    let _: usize = redis::cmd("ACL")
        .arg("DELUSER")
        .arg(&user)
        .query_async(&mut connection)
        .await
        .unwrap();
}

async fn marker(connection: &mut redis::aio::MultiplexedConnection, namespace: &str) -> String {
    redis::cmd("HGET")
        .arg(format!("{}meta", prefix(namespace)))
        .arg("dirty")
        .query_async(connection)
        .await
        .unwrap()
}

/// Damage that a check finds before the first write quarantines too.
#[tokio::test]
#[ignore = "requires the owned disposable Redis fixture"]
async fn damage_found_before_any_write_quarantines() {
    let mut connection = raw().await;
    for damage in ["wrong type", "extra entry", "sequence behind the stream"] {
        let namespace = unique("damage");
        let broker = RedisBroker::provision(configuration(&namespace))
            .await
            .unwrap();
        broker
            .subscribe(subscription("orders", "one", StartPosition::Earliest))
            .await
            .unwrap();
        let base = prefix(&namespace);
        let groups: Vec<String> = redis::cmd("SMEMBERS")
            .arg(format!("{base}groups:{}", digest(b"orders")))
            .query_async(&mut connection)
            .await
            .unwrap();
        let ready = format!("{base}ready:{}", groups[0]);
        let command = match damage {
            "wrong type" => redis::cmd("SET").arg(&ready).arg("1").to_owned(),
            "extra entry" => redis::cmd("ZADD")
                .arg(&ready)
                .arg("1")
                .arg("0000000000000099")
                .to_owned(),
            _ => {
                let published = broker.publish(publication("orders", "before")).await;
                assert!(published.is_ok());
                redis::cmd("HSET")
                    .arg(format!("{base}meta"))
                    .arg("sequence")
                    .arg("1")
                    .to_owned()
            }
        };
        let _: redis::Value = command.query_async(&mut connection).await.unwrap();
        assert!(
            matches!(
                broker.publish(publication("orders", "first")).await,
                Err(MessagingError::CorruptStorage { .. })
            ),
            "{damage}"
        );
        assert_eq!(marker(&mut connection, &namespace).await, "1", "{damage}");
    }
}

/// A creation that Redis refuses at its first or second write leaves nothing,
/// so it succeeds once the permission is there.
#[tokio::test]
#[ignore = "requires the owned disposable Redis fixture"]
async fn a_refused_creation_can_be_repeated() {
    let mut connection = raw().await;
    let user = format!("creator-{}", uuid::Uuid::new_v4().simple());
    let acl = |rules: &[&str]| {
        let mut command = redis::cmd("ACL");
        command.arg("SETUSER").arg(&user).arg("on");
        command.arg(format!(">{}", password())).arg("~*");
        command.arg("+@all").arg(rules).to_owned()
    };
    for denied in [&["-xadd"][..], &["-hset"], &["-hset", "-del"]] {
        let namespace = unique("creation");
        let config = RedisBrokerConfig::try_new(
            configuration(&namespace).broker().clone(),
            "fixture-generation",
            endpoint(),
            &user,
            password(),
        )
        .unwrap()
        .allow_loopback_for_tests()
        .unwrap();
        let _: () = acl(denied).query_async(&mut connection).await.unwrap();
        let refused = RedisBroker::provision(config.clone()).await.err();
        let _: () = acl(&[]).query_async(&mut connection).await.unwrap();
        if denied.len() == 2 {
            // The stream could not be removed either; it is all that remains.
            for error in [refused, RedisBroker::provision(config.clone()).await.err()] {
                assert!(matches!(error, Some(MessagingError::CorruptStorage { .. })));
            }
            let removed: usize = redis::cmd("DEL")
                .arg(format!("{}log", prefix(&namespace)))
                .query_async(&mut connection)
                .await
                .unwrap();
            assert_eq!(removed, 1);
        } else {
            assert!(
                matches!(refused, Some(MessagingError::StorageUnavailable { .. })),
                "{denied:?}"
            );
        }
        let broker = RedisBroker::provision(config).await.unwrap();
        assert!(broker.publish(publication("orders", "first")).await.is_ok());
    }
    let _: usize = redis::cmd("ACL")
        .arg("DELUSER")
        .arg(&user)
        .query_async(&mut connection)
        .await
        .unwrap();
}
