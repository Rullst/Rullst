//! Store operations dropped at any point return their connection outside a
//! transaction (see `cancelled_begin`).

use super::cancelled_begin::{self, RUNS, Server};
use rullst_capital::{
    BillingSubject, QuotaRequest, QuotaStore as _, SqlQuotaBackend, SqlQuotaStore,
};

pub async fn exercise_quota(store: &SqlQuotaStore) {
    let server = match store.backend() {
        SqlQuotaBackend::Postgres => Server::Postgres,
        SqlQuotaBackend::Mysql => Server::MySql,
        SqlQuotaBackend::Sqlite => Server::Sqlite,
        backend => panic!("no transaction probe for {backend:?}"),
    };
    let subject = BillingSubject::try_new("workspace", "dropped-team").expect("subject");
    let request = |key: String| {
        QuotaRequest::try_new(subject.clone(), "projects", key, 1, 1_000_000).expect("request")
    };
    // The counter exists before the first run, so every run takes the same
    // path.
    store
        .reserve(&request("dropped-first".to_owned()))
        .await
        .expect("first reservation of the counter");

    let before = store.usage(&subject, "projects").await.expect("usage");
    let requests: Vec<_> = (0..RUNS)
        .map(|run| request(format!("dropped-reserve-{run}")))
        .collect();
    cancelled_begin::assert_dropping_leaves_no_transaction(
        store.pool(),
        server,
        "reserving quota",
        |run| store.reserve(&requests[run]),
    )
    .await
    .expect("the first reservation");
    // The pool still serves the store, and a dropped reservation is whole or
    // absent: the counter holds one unit for each claim that exists.
    let mut held = 0;
    for request in &requests {
        let grant = store.reserve(request).await.expect("reservation");
        if grant.is_replay() {
            held += 1;
        } else {
            assert!(store.release(&grant).await.expect("release"));
        }
    }
    assert_eq!(
        store.usage(&subject, "projects").await.expect("usage"),
        before + held
    );

    let mut grants = Vec::new();
    for run in 0..RUNS {
        let grant = store
            .reserve(&request(format!("dropped-release-{run}")))
            .await
            .expect("reservation to release");
        grants.push(grant);
    }
    cancelled_begin::assert_dropping_leaves_no_transaction(
        store.pool(),
        server,
        "releasing quota",
        |run| store.release(&grants[run]),
    )
    .await
    .expect("the first release");
    store
        .usage(&subject, "projects")
        .await
        .expect("the pool still serves the store");
}

#[cfg(feature = "webhook-sql")]
pub async fn exercise_webhook_replay(store: &rullst_capital::SqlWebhookReplayStore) {
    use rullst_capital::SqlWebhookBackend;
    let server = match store.backend() {
        SqlWebhookBackend::Postgres => Server::Postgres,
        SqlWebhookBackend::Mysql => Server::MySql,
        SqlWebhookBackend::Sqlite => Server::Sqlite,
        backend => panic!("no transaction probe for {backend:?}"),
    };
    // A full store refuses a claim after the same statements, so the store's
    // small capacity does not matter here.
    let keys: Vec<_> = (0..RUNS).map(|run| format!("evt_dropped_{run}")).collect();
    cancelled_begin::assert_dropping_leaves_no_transaction(
        store.pool(),
        server,
        "recording an event key",
        |run| store.check_and_record_event_key("stripe", &keys[run]),
    )
    .await
    .expect("the first event key");
    let payloads: Vec<_> = (0..RUNS)
        .map(|run| format!("dropped-payload-{run}").into_bytes())
        .collect();
    cancelled_begin::assert_dropping_leaves_no_transaction(
        store.pool(),
        server,
        "recording a payload",
        |run| store.check_and_record_payload("stripe", &payloads[run]),
    )
    .await
    .expect("the first payload");
}

/// The Stripe event inbox on the application's pool.
#[cfg(feature = "webhook-sql")]
pub async fn exercise_stripe_inbox(
    pool: &rullst_orm::RullstPool,
    backend: rullst_capital::SqlWebhookBackend,
) {
    use super::stripe_inbox_support::{inbox, snapshot, verify};
    use rullst_capital::{SqlWebhookBackend, StripeInboxOutcome};
    let server = match backend {
        SqlWebhookBackend::Postgres => Server::Postgres,
        SqlWebhookBackend::Mysql => Server::MySql,
        SqlWebhookBackend::Sqlite => Server::Sqlite,
        backend => panic!("no transaction probe for {backend:?}"),
    };
    let store = inbox(pool, backend, "dropped", 1_000);
    store.prepare_schema().await.expect("inbox schema");
    cancelled_begin::assert_dropping_leaves_no_transaction(
        pool,
        server,
        "preparing the inbox schema",
        |_| store.prepare_schema(),
    )
    .await
    .expect("the first schema preparation");

    let events: Vec<_> = (0..RUNS)
        .map(|run| verify(&snapshot(&format!("evt_dropped_{run}")), false))
        .collect();
    let first = cancelled_begin::assert_dropping_leaves_no_transaction(
        pool,
        server,
        "processing an event",
        |run| {
            store.process(&events[run], |_, _| {
                Box::pin(async { Ok(StripeInboxOutcome::Applied) })
            })
        },
    )
    .await
    .expect("the first event");
    assert!(!first.is_duplicate());
    // The pool still serves the inbox: every event is now processed once.
    for event in &events {
        let result = store
            .process(event, |_, _| {
                Box::pin(async { Ok(StripeInboxOutcome::Applied) })
            })
            .await
            .expect("processed event");
        assert_eq!(result.outcome(), StripeInboxOutcome::Applied);
    }
}
