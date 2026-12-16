//! Reads commit nothing when neither the revision nor the clock's
//! high-water second moved (REL-SI-01): `learning_access` gates every lesson
//! request, so it must not cost one durable write each.
use super::*;

fn wal_bytes(temp: &tempfile::TempDir) -> u64 {
    std::fs::metadata(temp.path().join("supervision.sqlite-wal"))
        .map(|metadata| metadata.len())
        .unwrap_or(0)
}

#[tokio::test]
async fn reads_within_one_second_write_nothing() {
    let (temp, store, clock) = fixture().await;
    let learner = context("learner-a");
    let course = OpaqueId::new("course-a").unwrap();
    clock.set(1001);
    assert_eq!(
        store
            .learning_access(&learner, &scope(), &course)
            .await
            .unwrap(),
        AccessDecision::Unmanaged
    );
    let after_first = wal_bytes(&temp);
    for _ in 0..50 {
        store
            .learning_access(&learner, &scope(), &course)
            .await
            .unwrap();
        store
            .authority(&operator(), &key(AuthorityAction::ExamReview))
            .await
            .unwrap();
    }
    assert_eq!(wal_bytes(&temp), after_first);
    // The measure sees a write: a read in a later second records the
    // clock's high-water mark.
    clock.set(1002);
    store
        .learning_access(&learner, &scope(), &course)
        .await
        .unwrap();
    assert!(wal_bytes(&temp) > after_first);
}

#[tokio::test]
async fn a_read_in_a_later_second_still_moves_the_high_water_mark() {
    let (_temp, store, clock) = fixture().await;
    let learner = context("learner-a");
    let course = OpaqueId::new("course-a").unwrap();
    store
        .learning_access(&learner, &scope(), &course)
        .await
        .unwrap();
    clock.set(1005);
    store
        .learning_access(&learner, &scope(), &course)
        .await
        .unwrap();
    clock.set(1003);
    assert!(matches!(
        store.learning_access(&learner, &scope(), &course).await,
        Err(Error::Clock)
    ));
}

#[tokio::test]
async fn writes_in_the_same_second_keep_their_revisions() {
    let (_temp, store, _clock) = fixture().await;
    let first = store
        .provision_authority(&operator(), &key(AuthorityAction::ExamReview), None, 2000)
        .await
        .unwrap();
    let second = store
        .provision_authority(
            &operator(),
            &key(AuthorityAction::ParentalManage),
            None,
            2000,
        )
        .await
        .unwrap();
    assert!(second.revision().value() > first.revision().value());
}
