#![cfg(all(feature = "bunny", feature = "sqlite"))]
//! A create whose connection never opened sent nothing, so it is sent again
//! (13.1); a create that may have reached the provider still never is.
mod support;
use rullst_media::{bunny::BunnyStream, sqlite::*, *};
use support::*;

/// A loopback origin nothing listens on.
async fn closed_origin() -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    format!("http://{}", listener.local_addr().unwrap())
}

/// Sends creates to a closed port while `down`, everything else to `inner`.
struct Outage {
    inner: BunnyStream,
    closed: BunnyStream,
    down: std::sync::atomic::AtomicBool,
}
impl Outage {
    async fn new(fixture: &Fixture) -> Self {
        Self {
            inner: fixture.provider(),
            closed: BunnyStream::for_protocol_tests(config("fixture"), closed_origin().await)
                .unwrap(),
            down: true.into(),
        }
    }
    fn restore(&self) {
        self.down.store(false, std::sync::atomic::Ordering::SeqCst);
    }
    fn target(&self) -> &BunnyStream {
        if self.down.load(std::sync::atomic::Ordering::SeqCst) {
            &self.closed
        } else {
            &self.inner
        }
    }
}
impl VideoProvider for Outage {
    fn binding(&self) -> ProviderBinding {
        self.inner.binding()
    }
    async fn create(&self, marker: &str) -> Result<RemoteVideo, MediaError> {
        self.target().create(marker).await
    }
    async fn create_reporting_unsent(&self, marker: &str) -> Result<RemoteVideo, CreateFailure> {
        self.target().create_reporting_unsent(marker).await
    }
    async fn find_created(&self, marker: &str) -> Result<Option<RemoteVideo>, MediaError> {
        self.target().find_created(marker).await
    }
    async fn get(&self, video: &VideoId) -> Result<Option<RemoteVideo>, MediaError> {
        self.target().get(video).await
    }
    async fn update(&self, video: &VideoId, metadata: &Metadata) -> Result<(), MediaError> {
        self.target().update(video, metadata).await
    }
    async fn delete(&self, video: &VideoId) -> Result<(), MediaError> {
        self.target().delete(video).await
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

async fn service<P: VideoProvider>(
    provider: P,
    dir: &tempfile::TempDir,
    clock: TestClock,
) -> MediaService<P, TestClock> {
    let store = SqliteMedia::initialize(
        dir.path().join("video.sqlite"),
        StoreConfig::testing(provider.binding(), 32).unwrap(),
        clock,
    )
    .await
    .unwrap();
    MediaService::new(provider, store).unwrap()
}

fn creates(fixture: &Fixture) -> usize {
    let remote = fixture.remote.lock().unwrap();
    remote.calls.iter().filter(|call| *call == "create").count()
}

#[tokio::test]
async fn a_create_that_never_connected_is_sent_by_the_next_reconcile() {
    let fixture = Fixture::new().await;
    let dir = tempfile::tempdir().unwrap();
    let app = service(Outage::new(&fixture).await, &dir, TestClock::new()).await;
    let (auth, teacher, id, scope) = (
        Auth::new(),
        reference("teacher"),
        reference("lesson"),
        scope(),
    );
    // The outage may last longer than one attempt.
    assert_eq!(
        app.create(&auth, &teacher, &scope, &id, metadata())
            .await
            .unwrap_err(),
        MediaError::Unavailable
    );
    assert_eq!(
        app.reconcile(&auth, &teacher, &scope, &id)
            .await
            .unwrap_err(),
        MediaError::Unavailable
    );
    let waiting = app.get(&auth, &teacher, &scope, &id).await.unwrap();
    assert!(waiting.pending);
    assert_eq!(waiting.failure, None);
    assert_eq!(waiting.lifecycle, Lifecycle::Creating);
    app.provider().restore();
    let created = app.reconcile(&auth, &teacher, &scope, &id).await.unwrap();
    assert!(!created.pending);
    assert_eq!(created.lifecycle, Lifecycle::Active);
    assert_eq!(creates(&fixture), 1);
    assert_eq!(fixture.remote.lock().unwrap().videos.len(), 1);
    app.close().await;
}

/// Forwards nothing about unsent requests, as a wrapper written for 13.0.
struct Wrapper(Outage);
impl VideoProvider for Wrapper {
    fn binding(&self) -> ProviderBinding {
        self.0.binding()
    }
    async fn create(&self, marker: &str) -> Result<RemoteVideo, MediaError> {
        self.0.create(marker).await
    }
    async fn find_created(&self, marker: &str) -> Result<Option<RemoteVideo>, MediaError> {
        self.0.find_created(marker).await
    }
    async fn get(&self, video: &VideoId) -> Result<Option<RemoteVideo>, MediaError> {
        self.0.get(video).await
    }
    async fn update(&self, video: &VideoId, metadata: &Metadata) -> Result<(), MediaError> {
        self.0.update(video, metadata).await
    }
    async fn delete(&self, video: &VideoId) -> Result<(), MediaError> {
        self.0.delete(video).await
    }
    fn upload(&self, video: &VideoId, now: i64, ttl: u32) -> Result<UploadGrant, MediaError> {
        self.0.upload(video, now, ttl)
    }
    fn playback(
        &self,
        video: &VideoId,
        now: i64,
        ttl: u32,
        kind: PlaybackKind,
    ) -> Result<PlaybackGrant, MediaError> {
        self.0.playback(video, now, ttl, kind)
    }
}

#[tokio::test]
async fn a_provider_that_does_not_report_unsent_creates_keeps_the_search_only_rule() {
    let fixture = Fixture::new().await;
    let dir = tempfile::tempdir().unwrap();
    let clock = TestClock::new();
    let app = service(Wrapper(Outage::new(&fixture).await), &dir, clock.clone()).await;
    let (auth, teacher, id, scope) = (
        Auth::new(),
        reference("teacher"),
        reference("lesson"),
        scope(),
    );
    let create = app.create(&auth, &teacher, &scope, &id, metadata());
    assert_eq!(create.await.unwrap_err(), MediaError::Unavailable);
    app.provider().0.restore();
    let early = app.reconcile(&auth, &teacher, &scope, &id).await;
    assert_eq!(early.unwrap_err(), MediaError::Busy);
    clock.advance(46);
    let searched = app.reconcile(&auth, &teacher, &scope, &id).await;
    assert_eq!(searched.unwrap_err(), MediaError::Uncertain);
    let stopped = app.get(&auth, &teacher, &scope, &id).await.unwrap();
    assert_eq!(stopped.failure, Some(OperationFailure::CreationUnconfirmed));
    assert_eq!(creates(&fixture), 0);
    app.close().await;
}

#[tokio::test]
async fn an_unsent_search_after_a_sent_create_never_allows_another_create() {
    let fixture = Fixture::new().await;
    let dir = tempfile::tempdir().unwrap();
    let clock = TestClock::new();
    let app = service(Outage::new(&fixture).await, &dir, clock.clone()).await;
    let (auth, teacher, id, scope) = (
        Auth::new(),
        reference("teacher"),
        reference("lesson"),
        scope(),
    );
    app.provider().restore();
    fixture.remote.lock().unwrap().lost_create = true;
    let create = app.create(&auth, &teacher, &scope, &id, metadata());
    assert_eq!(create.await.unwrap_err(), MediaError::Unavailable);
    assert_eq!(creates(&fixture), 1);
    // The provider then becomes unreachable, and the video is gone after it.
    app.provider()
        .down
        .store(true, std::sync::atomic::Ordering::SeqCst);
    clock.advance(46);
    let search = app.reconcile(&auth, &teacher, &scope, &id).await;
    assert_eq!(search.unwrap_err(), MediaError::Unavailable);
    app.provider().restore();
    fixture.remote.lock().unwrap().videos.clear();
    clock.advance(46);
    let error = app.reconcile(&auth, &teacher, &scope, &id).await;
    assert_eq!(error.unwrap_err(), MediaError::Uncertain);
    let stopped = app.get(&auth, &teacher, &scope, &id).await.unwrap();
    assert_eq!(stopped.failure, Some(OperationFailure::CreationUnconfirmed));
    assert_eq!(creates(&fixture), 1);
    app.close().await;
}

#[tokio::test]
async fn a_connection_closed_after_the_request_is_not_reported_unsent() {
    // Accepts the connection and drops it without an answer.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut byte = [0];
            let _ = tokio::io::AsyncReadExt::read(&mut socket, &mut byte).await;
        }
    });
    let marker = format!("rullst-video-{}", "0".repeat(32));
    let provider = BunnyStream::for_protocol_tests(config("fixture"), origin).unwrap();
    let failure = provider.create_reporting_unsent(&marker).await.unwrap_err();
    assert_eq!(failure.error(), MediaError::Unavailable);
    assert!(!failure.is_unsent());
    server.abort();

    let provider =
        BunnyStream::for_protocol_tests(config("fixture"), closed_origin().await).unwrap();
    let failure = provider.create_reporting_unsent(&marker).await.unwrap_err();
    assert_eq!(failure.error(), MediaError::Unavailable);
    assert!(failure.is_unsent());
    assert_eq!(
        provider.create(&marker).await.unwrap_err(),
        MediaError::Unavailable
    );
    assert_eq!(MediaError::from(failure), MediaError::Unavailable);
}
