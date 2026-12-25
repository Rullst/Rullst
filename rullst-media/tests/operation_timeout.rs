#![cfg(all(feature = "bunny", feature = "sqlite"))]
//! The total time of one public operation (13.1): 20 seconds by default,
//! 5 to 120 seconds with `MediaService::with_operation_timeout`, applied to
//! every call, and the lease of a claimed intent outlives it. Offline Bunny
//! adapter wrapped by a provider whose metadata update is slow; no network.
mod support;
use rullst_media::{bunny::BunnyStream, sqlite::*, *};
use std::{
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use support::*;

/// Longer than the default timeout, so that no update taking this long ends
/// well unless a longer timeout was configured.
const SLOW_UPDATE: Duration = Duration::from_secs(21);

/// Offline Bunny Stream whose `update` waits `delay` first, or never ends
/// while `hang` is set and says so through `held`.
struct Slow {
    inner: BunnyStream,
    delay: Mutex<Duration>,
    hang: AtomicBool,
    held: tokio::sync::Notify,
}
impl VideoProvider for Slow {
    fn binding(&self) -> ProviderBinding {
        self.inner.binding()
    }
    async fn create(&self, marker: &str) -> Result<RemoteVideo, MediaError> {
        self.inner.create(marker).await
    }
    async fn find_created(&self, marker: &str) -> Result<Option<RemoteVideo>, MediaError> {
        self.inner.find_created(marker).await
    }
    async fn get(&self, video: &VideoId) -> Result<Option<RemoteVideo>, MediaError> {
        self.inner.get(video).await
    }
    async fn update(&self, video: &VideoId, metadata: &Metadata) -> Result<(), MediaError> {
        if self.hang.load(Ordering::SeqCst) {
            self.held.notify_one();
            std::future::pending::<()>().await;
        }
        let delay = *self.delay.lock().unwrap();
        tokio::time::sleep(delay).await;
        self.inner.update(video, metadata).await
    }
    async fn delete(&self, video: &VideoId) -> Result<(), MediaError> {
        self.inner.delete(video).await
    }
    fn upload(&self, video: &VideoId, now: i64, ttl: u32) -> Result<UploadGrant, MediaError> {
        self.inner.upload(video, now, ttl)
    }
    fn playback(
        &self,
        video: &VideoId,
        now: i64,
        ttl: u32,
        kind: PlaybackKind,
    ) -> Result<PlaybackGrant, MediaError> {
        self.inner.playback(video, now, ttl, kind)
    }
}

async fn service(dir: &tempfile::TempDir, clock: TestClock) -> MediaService<Slow, TestClock> {
    let provider = Slow {
        inner: BunnyStream::new(config("offline")).unwrap(),
        delay: Mutex::new(Duration::ZERO),
        hang: AtomicBool::new(false),
        held: tokio::sync::Notify::new(),
    };
    let store = SqliteMedia::initialize(
        dir.path().join("video.sqlite"),
        StoreConfig::testing(provider.binding(), 32).unwrap(),
        clock,
    )
    .await
    .unwrap();
    MediaService::new(provider, store).unwrap()
}

fn renamed() -> Metadata {
    Metadata::new("Renamed lesson", "New transcript.").unwrap()
}

#[tokio::test]
async fn the_default_is_twenty_seconds_and_the_range_is_five_to_one_hundred_twenty() {
    let dir = tempfile::tempdir().unwrap();
    let app = service(&dir, TestClock::new()).await;
    assert_eq!(app.operation_timeout(), Duration::from_secs(20));
    let app = app.with_operation_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(app.operation_timeout(), Duration::from_secs(5));
    let app = app
        .with_operation_timeout(Duration::from_millis(45_500))
        .unwrap();
    assert_eq!(app.operation_timeout(), Duration::from_millis(45_500));
    let app = app
        .with_operation_timeout(Duration::from_secs(120))
        .unwrap();
    assert_eq!(app.operation_timeout(), Duration::from_secs(120));
    app.close().await;
    for invalid in [
        Duration::ZERO,
        Duration::from_secs(5) - Duration::from_nanos(1),
        Duration::from_secs(120) + Duration::from_nanos(1),
        Duration::MAX,
    ] {
        let dir = tempfile::tempdir().unwrap();
        let error = service(&dir, TestClock::new())
            .await
            .with_operation_timeout(invalid)
            .err();
        assert_eq!(error, Some(MediaError::OperationTimeoutOutOfRange));
    }
    let message = MediaError::OperationTimeoutOutOfRange.to_string();
    assert!(message.contains("with_operation_timeout"), "{message}");
}

#[tokio::test]
async fn the_configured_timeout_ends_a_slower_update() {
    let dir = tempfile::tempdir().unwrap();
    let app = service(&dir, TestClock::new())
        .await
        .with_operation_timeout(Duration::from_secs(5))
        .unwrap();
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
    *app.provider().delay.lock().unwrap() = SLOW_UPDATE;
    let started = Instant::now();
    let error = app
        .update(&auth, &teacher, &scope, &id, created.revision, renamed())
        .await
        .unwrap_err();
    let elapsed = started.elapsed();
    assert_eq!(error, MediaError::Uncertain);
    assert!(elapsed >= Duration::from_secs(5), "{elapsed:?}");
    // Far from both: a slow machine passes, the default timeout does not.
    assert!(elapsed < Duration::from_secs(20), "{elapsed:?}");
    // The intent stays journaled for reconcile; nothing reached the provider.
    let left = app.get(&auth, &teacher, &scope, &id).await.unwrap();
    assert!(left.pending);
    let video = left.video.unwrap();
    let remote = app.provider().get(&video).await.unwrap().unwrap();
    assert_eq!(remote.title, metadata().title());
    app.close().await;
}

#[tokio::test]
async fn a_longer_timeout_lets_the_same_update_finish() {
    let dir = tempfile::tempdir().unwrap();
    let app = service(&dir, TestClock::new())
        .await
        .with_operation_timeout(Duration::from_secs(90))
        .unwrap();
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
    *app.provider().delay.lock().unwrap() = SLOW_UPDATE;
    let started = Instant::now();
    let updated = app
        .update(&auth, &teacher, &scope, &id, created.revision, renamed())
        .await
        .unwrap();
    assert!(started.elapsed() >= SLOW_UPDATE);
    assert!(!updated.pending);
    assert_eq!(updated.metadata.title(), "Renamed lesson");
    app.close().await;
}

/// Cancels an update while the provider holds it, then checks that its
/// intent stays leased for `lease` seconds and is driven afterwards.
async fn lease_outlives(timeout: Duration, lease: i64) {
    let dir = tempfile::tempdir().unwrap();
    let clock = TestClock::new();
    let app = service(&dir, clock.clone())
        .await
        .with_operation_timeout(timeout)
        .unwrap();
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
    app.provider().hang.store(true, Ordering::SeqCst);
    tokio::select! {
        ended = app.update(&auth, &teacher, &scope, &id, created.revision, renamed()) => {
            panic!("the provider did not hold the update: {ended:?}")
        }
        () = app.provider().held.notified() => {}
    }
    app.provider().hang.store(false, Ordering::SeqCst);
    let left = app.get(&auth, &teacher, &scope, &id).await.unwrap();
    assert!(left.pending);
    clock.advance(lease - 1);
    assert_eq!(
        app.reconcile(&auth, &teacher, &scope, &id)
            .await
            .unwrap_err(),
        MediaError::Busy
    );
    clock.advance(1);
    let driven = app.reconcile(&auth, &teacher, &scope, &id).await.unwrap();
    assert!(!driven.pending);
    assert_eq!(driven.metadata.title(), "Renamed lesson");
    app.close().await;
}

#[tokio::test]
async fn the_lease_stays_forty_five_seconds_up_to_a_twenty_second_timeout() {
    lease_outlives(Duration::from_secs(5), 45).await;
    lease_outlives(Duration::from_secs(20), 45).await;
}

#[tokio::test]
async fn the_lease_outlives_a_longer_timeout_by_twenty_five_seconds() {
    lease_outlives(Duration::from_secs(21), 46).await;
    lease_outlives(Duration::from_millis(30_500), 56).await;
    lease_outlives(Duration::from_secs(120), 145).await;
}
