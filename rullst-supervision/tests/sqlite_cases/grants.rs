//! Expired grants of any tenant give their store-wide slot back to a new
//! grant (REL-SI-02), as retired sessions and expired events do.
use super::*;

fn tenant_key(tenant: &str, action: AuthorityAction) -> AuthorityKey {
    AuthorityKey::new(
        Scope::new(tenant, "learner-a", "resource-a").unwrap(),
        "delegate",
        action,
    )
    .unwrap()
}

fn tenant_operator(tenant: &str) -> Operator {
    Operator::new(Context::new(tenant, "operator").unwrap(), "checked").unwrap()
}

#[tokio::test]
async fn expired_grants_of_another_tenant_never_block_provisioning() {
    let temp = tempfile::tempdir().unwrap();
    let clock = TestClock::new();
    let limits = Limits::new(2, 16, 128, 16).unwrap();
    let store = SqliteSupervision::initialize(
        temp.path().join("grants.sqlite"),
        StoreConfig::new("epoch", limits, 3600, 600).unwrap(),
        clock.clone(),
    )
    .await
    .unwrap();
    let (school_a, school_b) = (tenant_operator("school-a"), tenant_operator("school-b"));
    let expiring = tenant_key("school-a", AuthorityAction::ExamReview);
    let live = tenant_key("school-a", AuthorityAction::ParentalManage);
    let wanted = tenant_key("school-b", AuthorityAction::ParentalManage);
    store
        .provision_authority(&school_a, &expiring, None, 1100)
        .await
        .unwrap();

    // With room left, an expired grant stays readable: only a full store
    // removes expired grants.
    clock.set(1100);
    store
        .provision_authority(&school_a, &live, None, 5000)
        .await
        .unwrap();
    assert!(
        store
            .authority(&school_a, &expiring)
            .await
            .unwrap()
            .is_some()
    );

    // Full, and school-b cannot purge school-a's expired grant: provisioning
    // removes it instead of refusing for capacity.
    let granted = store
        .provision_authority(&school_b, &wanted, None, 5000)
        .await
        .unwrap();
    assert_eq!(granted.expires_at(), 5000);
    assert!(
        store
            .authority(&school_a, &expiring)
            .await
            .unwrap()
            .is_none()
    );
    assert!(store.authority(&school_a, &live).await.unwrap().is_some());
    assert!(store.authority(&school_b, &wanted).await.unwrap().is_some());

    // Live grants are never removed: the store is full again.
    assert!(matches!(
        store
            .provision_authority(
                &school_b,
                &tenant_key("school-b", AuthorityAction::ExamReview),
                None,
                5000
            )
            .await,
        Err(Error::Capacity)
    ));
}

#[tokio::test]
async fn a_grant_that_has_not_expired_keeps_its_slot() {
    let temp = tempfile::tempdir().unwrap();
    let clock = TestClock::new();
    let limits = Limits::new(1, 16, 128, 16).unwrap();
    let store = SqliteSupervision::initialize(
        temp.path().join("grants.sqlite"),
        StoreConfig::new("epoch", limits, 3600, 600).unwrap(),
        clock.clone(),
    )
    .await
    .unwrap();
    let held = tenant_key("school-a", AuthorityAction::ExamReview);
    store
        .provision_authority(&tenant_operator("school-a"), &held, None, 1100)
        .await
        .unwrap();
    clock.set(1099);
    assert!(matches!(
        store
            .provision_authority(
                &tenant_operator("school-b"),
                &tenant_key("school-b", AuthorityAction::ExamReview),
                None,
                2000
            )
            .await,
        Err(Error::Capacity)
    ));
    assert!(
        store
            .authority(&tenant_operator("school-a"), &held)
            .await
            .unwrap()
            .is_some()
    );
}
