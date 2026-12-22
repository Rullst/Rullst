//! Consumer-group retirement against the owned Redis (13.1).

use super::redis_support::*;
use super::support::run_retire_contract;
use rullst_messaging::*;

#[tokio::test]
#[ignore = "requires the owned disposable Redis fixture"]
async fn retired_groups_release_purge_capacity_and_their_keys() {
    let namespace = unique("retire");
    let limits = BrokerConfig::try_new(&namespace)
        .unwrap()
        .with_limits(3, 2, 5, 4096)
        .unwrap();
    let broker = RedisBroker::provision(configuration_with(limits))
        .await
        .unwrap();
    run_retire_contract(&broker).await;

    let prefix = prefix(&namespace);
    let group = format!("{}:{}", digest(b"orders"), digest(b"b"));
    let mut connection = raw().await;
    for index in ["ready:", "state:", "done:", "dead:"] {
        let exists: u8 = redis::cmd("EXISTS")
            .arg(format!("{prefix}{index}{group}"))
            .query_async(&mut connection)
            .await
            .unwrap();
        assert_eq!(exists, 0, "{index}");
    }
    // Only the signature sentinel is left: every lease token was revoked or settled.
    let tokens: usize = redis::cmd("HLEN")
        .arg(format!("{prefix}tokens"))
        .query_async(&mut connection)
        .await
        .unwrap();
    assert_eq!(tokens, 1);
    let groups: Vec<String> = redis::cmd("SMEMBERS")
        .arg(format!("{prefix}groups:{}", digest(b"orders")))
        .query_async(&mut connection)
        .await
        .unwrap();
    assert!(groups.is_empty());

    // The namespace is still consistent: a reopened broker serves it.
    let reopened = RedisBroker::connect(configuration_with(
        BrokerConfig::try_new(&namespace)
            .unwrap()
            .with_limits(3, 2, 5, 4096)
            .unwrap(),
    ))
    .await
    .unwrap();
    assert!(
        reopened
            .retire_group(RetireGroupRequest::try_new("audit", "y").unwrap())
            .await
            .unwrap()
            .was_retired()
    );
}
