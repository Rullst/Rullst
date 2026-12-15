#![cfg(all(feature = "bunny", feature = "sqlite"))]
//! An intent left behind by a call that failed or timed out is driven by the
//! next update, delete, refresh or publish once its lease ran out, instead of
//! answering `Busy` until an explicit `reconcile` (13.1). The call then keeps
//! its own optimistic check: the driven intent moved the revision, so it
//! returns `Conflict` and the caller re-reads. Loopback Bunny protocol
//! fixture only; no Bunny Stream account.
mod support;
use rullst_media::{bunny::BunnyStream, sqlite::*, *};
use support::*;

async fn service(
    fixture: &Fixture,
    dir: &tempfile::TempDir,
    clock: TestClock,
) -> MediaService<BunnyStream, TestClock> {
    let provider = fixture.provider();
    let store = SqliteMedia::initialize(
        dir.path().join("video.sqlite"),
        StoreConfig::testing(provider.binding(), 32).unwrap(),
        clock,
    )
    .await
    .unwrap();
    MediaService::new(provider, store).unwrap()
}

fn fail_reads(fixture: &Fixture, fail: bool) {
    fixture.remote.lock().unwrap().fail_reads = fail;
}

/// Reads the asset after a call drove an abandoned intent and returned
/// `Conflict`: the intent is done and the revision moved past `stale`.
async fn driven(
    app: &MediaService<BunnyStream, TestClock>,
    auth: &Auth,
    actor: &Reference,
    scope: &Scope,
    id: &Reference,
    stale: i64,
) -> Asset {
    let current = app.get(auth, actor, scope, id).await.unwrap();
    assert!(!current.pending);
    assert!(current.revision > stale);
    current
}

#[tokio::test]
async fn publish_drives_a_refresh_a_failed_notification_left() {
    let fixture = Fixture::new().await;
    let dir = tempfile::tempdir().unwrap();
    let clock = TestClock::new();
    let app = service(&fixture, &dir, clock.clone()).await;
    let (auth, teacher, id, scope) = (
        Auth::new(),
        reference("teacher"),
        reference("lesson"),
        scope(),
    );
    let created = app
        .create(&auth, &teacher, &scope, &id, metadata())
        .await
        .unwrap();
    let video = created.video.unwrap();
    fixture.ready(&video);
    let event = notification(app.provider(), &video, 3);
    fail_reads(&fixture, true);
    assert_eq!(
        app.notification(&event).await.unwrap_err(),
        MediaError::Unavailable
    );
    fail_reads(&fixture, false);
    let left = app.get(&auth, &teacher, &scope, &id).await.unwrap();
    assert!(left.pending);
    // Its lease runs for 45 seconds; until then the refresh is in flight.
    clock.advance(44);
    assert_eq!(
        app.publish(&auth, &teacher, &scope, &id, left.revision)
            .await
            .unwrap_err(),
        MediaError::Busy
    );
    clock.advance(1);
    assert_eq!(
        app.publish(&auth, &teacher, &scope, &id, left.revision)
            .await
            .unwrap_err(),
        MediaError::Conflict
    );
    let current = driven(&app, &auth, &teacher, &scope, &id, left.revision).await;
    assert_eq!(current.processing, Processing::Ready);
    assert!(!current.published);
    let published = app
        .publish(&auth, &teacher, &scope, &id, current.revision)
        .await
        .unwrap();
    assert!(published.published);
    assert!(!published.pending);
    assert_eq!(published.processing, Processing::Ready);
    // The failed notification was not consumed, so its retry still counts.
    assert!(app.notification(&event).await.unwrap());
    app.close().await;
}

#[tokio::test]
async fn update_refresh_and_delete_drive_an_abandoned_metadata_update() {
    let fixture = Fixture::new().await;
    let dir = tempfile::tempdir().unwrap();
    let clock = TestClock::new();
    let app = service(&fixture, &dir, clock.clone()).await;
    let (auth, teacher, id, scope) = (
        Auth::new(),
        reference("teacher"),
        reference("lesson"),
        scope(),
    );
    // The create binds the video, then its metadata update fails: the
    // update stays pending with an expired lease after 45 seconds.
    fail_reads(&fixture, true);
    assert_eq!(
        app.create(&auth, &teacher, &scope, &id, metadata())
            .await
            .unwrap_err(),
        MediaError::Unavailable
    );
    fail_reads(&fixture, false);
    let left = app.get(&auth, &teacher, &scope, &id).await.unwrap();
    assert_eq!(left.lifecycle, Lifecycle::Active);
    assert!(left.pending);
    let renamed = Metadata::new("Renamed lesson", "New transcript.").unwrap();
    assert_eq!(
        app.update(&auth, &teacher, &scope, &id, left.revision, renamed.clone())
            .await
            .unwrap_err(),
        MediaError::Busy
    );
    clock.advance(46);
    assert_eq!(
        app.update(&auth, &teacher, &scope, &id, left.revision, renamed.clone())
            .await
            .unwrap_err(),
        MediaError::Conflict
    );
    let current = driven(&app, &auth, &teacher, &scope, &id, left.revision).await;
    // The driven intent was the create's own metadata, not the rename.
    assert_eq!(current.metadata.title(), metadata().title());
    let updated = app
        .update(&auth, &teacher, &scope, &id, current.revision, renamed)
        .await
        .unwrap();
    assert!(!updated.pending);
    assert_eq!(updated.metadata.title(), "Renamed lesson");
    let video = updated.video.clone().unwrap();
    let remote = app.provider().get(&video).await.unwrap().unwrap();
    assert_eq!(remote.title, "Renamed lesson");

    // A refresh left behind is driven by the next refresh.
    fail_reads(&fixture, true);
    assert_eq!(
        app.refresh(&auth, &teacher, &scope, &id, updated.revision)
            .await
            .unwrap_err(),
        MediaError::Unavailable
    );
    fail_reads(&fixture, false);
    let left = app.get(&auth, &teacher, &scope, &id).await.unwrap();
    assert!(left.pending);
    clock.advance(46);
    assert_eq!(
        app.refresh(&auth, &teacher, &scope, &id, left.revision)
            .await
            .unwrap_err(),
        MediaError::Conflict
    );
    let current = driven(&app, &auth, &teacher, &scope, &id, left.revision).await;
    let refreshed = app
        .refresh(&auth, &teacher, &scope, &id, current.revision)
        .await
        .unwrap();
    assert!(!refreshed.pending);

    // A stale revision is a conflict before anything is driven.
    fail_reads(&fixture, true);
    assert_eq!(
        app.refresh(&auth, &teacher, &scope, &id, refreshed.revision)
            .await
            .unwrap_err(),
        MediaError::Unavailable
    );
    fail_reads(&fixture, false);
    let left = app.get(&auth, &teacher, &scope, &id).await.unwrap();
    clock.advance(46);
    assert_eq!(
        app.delete(&auth, &teacher, &scope, &id, refreshed.revision)
            .await
            .unwrap_err(),
        MediaError::Conflict
    );
    assert!(app.get(&auth, &teacher, &scope, &id).await.unwrap().pending);
    assert_eq!(
        app.delete(&auth, &teacher, &scope, &id, left.revision)
            .await
            .unwrap_err(),
        MediaError::Conflict
    );
    let current = driven(&app, &auth, &teacher, &scope, &id, left.revision).await;
    assert_eq!(current.lifecycle, Lifecycle::Active);
    let deleted = app
        .delete(&auth, &teacher, &scope, &id, current.revision)
        .await
        .unwrap();
    assert_eq!(deleted.lifecycle, Lifecycle::Deleted);
    assert!(!deleted.pending);
    assert!(app.provider().get(&video).await.unwrap().is_none());
    app.close().await;
}
