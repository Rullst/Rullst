use super::{ENDED, HEALTH, Health, OPEN, SUSPECT, ensure_open, state_after};

#[test]
fn only_errors_that_can_end_a_transaction_change_its_state() {
    for managed in [false, true] {
        for driver in ["postgres", "sqlite"] {
            assert_eq!(state_after(driver, Some("23505"), managed), SUSPECT);
            assert_eq!(state_after(driver, None, managed), SUSPECT);
        }
        assert_eq!(state_after("mysql", Some("HY000"), managed), SUSPECT);
        assert_eq!(state_after("mysql", Some("23000"), managed), OPEN);
        assert_eq!(state_after("mysql", None, managed), OPEN);
    }
    // A deadlock of another connection only asks for a probe.
    assert_eq!(state_after("mysql", Some("40001"), true), ENDED);
    assert_eq!(state_after("mysql", Some("40001"), false), SUSPECT);
}

#[test]
fn an_ended_transaction_stays_ended() {
    let health = Health::default();
    assert_eq!(health.state(), OPEN);
    health.raise(SUSPECT);
    health.raise(OPEN);
    assert_eq!(health.state(), SUSPECT);
    health.raise(ENDED);
    health.raise(SUSPECT);
    assert_eq!(health.state(), ENDED);
}

#[tokio::test]
async fn an_open_transaction_is_never_probed() {
    // No test of the library initializes the ORM, so a check that went past
    // the state would fail with `NotInitialized`.
    assert!(ensure_open().await.is_ok());
    let health = Health::default();
    assert!(health.scope(async { ensure_open().await }).await.is_ok());
    health.raise(SUSPECT);
    assert!(matches!(
        HEALTH.scope(health, async { ensure_open().await }).await,
        Err(crate::Error::NotInitialized)
    ));
}
