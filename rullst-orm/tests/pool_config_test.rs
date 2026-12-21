//! `Orm::init_with_config` applies the pool size and query timeout of its
//! `OrmConfig`, and refuses values out of range before it connects.
#![cfg(not(any(feature = "strict-postgres", feature = "strict-mysql")))]
#![allow(clippy::expect_used, clippy::unwrap_used)]

use rullst_orm::{Error, Orm, OrmConfig};
use std::time::Duration;

#[tokio::test]
async fn init_with_config_sizes_the_pool_and_sets_the_query_timeout() {
    // Out of range: nothing is initialized and the timeout is unchanged.
    for refused in [
        OrmConfig::default().with_max_connections(0),
        OrmConfig::default().with_query_timeout_secs(86_401),
    ] {
        let error = Orm::init_with_config("sqlite::memory:", refused)
            .await
            .expect_err("out of range");
        assert!(matches!(error, Error::Validation(_)), "{error:?}");
        assert!(matches!(Orm::pool(), Err(Error::NotInitialized)));
    }
    assert_eq!(
        rullst_orm::schema::get_query_timeout(),
        Some(Duration::from_secs(30))
    );

    let config = OrmConfig::default()
        .with_max_connections(3)
        .with_query_timeout_secs(7);
    Orm::init_with_config("sqlite::memory:", config)
        .await
        .expect("init");
    assert_eq!(Orm::pool().unwrap().options().get_max_connections(), 3);
    assert_eq!(
        rullst_orm::schema::get_query_timeout(),
        Some(Duration::from_secs(7))
    );
    // The timeout stays a runtime setting.
    Orm::set_query_timeout(0);
    assert_eq!(rullst_orm::schema::get_query_timeout(), None);
}
