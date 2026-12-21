//! The real Bunny Stream adapter behind a wrapper that can hold a metadata
//! update back for a while before sending it, to show the operation timeout
//! at work. Every other call goes straight to the adapter.
use rullst_media::{bunny::BunnyStream, *};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

pub struct Live {
    pub inner: BunnyStream,
    /// Waited before each metadata update is sent; zero normally.
    pub update_delay: Mutex<Duration>,
}
impl Live {
    pub fn set_delay(&self, delay: Duration) {
        if let Ok(mut current) = self.update_delay.lock() {
            *current = delay;
        }
    }
}

/// One adapter shared by the two services of the run.
#[derive(Clone)]
pub struct Shared(pub Arc<Live>);

impl VideoProvider for Shared {
    fn binding(&self) -> ProviderBinding {
        self.0.inner.binding()
    }
    async fn create(&self, marker: &str) -> Result<RemoteVideo, MediaError> {
        self.0.inner.create(marker).await
    }
    async fn find_created(&self, marker: &str) -> Result<Option<RemoteVideo>, MediaError> {
        self.0.inner.find_created(marker).await
    }
    async fn get(&self, video: &VideoId) -> Result<Option<RemoteVideo>, MediaError> {
        self.0.inner.get(video).await
    }
    async fn update(&self, video: &VideoId, metadata: &Metadata) -> Result<(), MediaError> {
        let delay = *self
            .0
            .update_delay
            .lock()
            .map_err(|_| MediaError::Storage)?;
        tokio::time::sleep(delay).await;
        self.0.inner.update(video, metadata).await
    }
    async fn delete(&self, video: &VideoId) -> Result<(), MediaError> {
        self.0.inner.delete(video).await
    }
    async fn list(&self, query: &ListQuery) -> Result<VideoPage, MediaError> {
        self.0.inner.list(query).await
    }
    fn upload(&self, video: &VideoId, now: i64, ttl: u32) -> Result<UploadGrant, MediaError> {
        self.0.inner.upload(video, now, ttl)
    }
    fn playback(
        &self,
        video: &VideoId,
        now: i64,
        ttl: u32,
        kind: PlaybackKind,
    ) -> Result<PlaybackGrant, MediaError> {
        self.0.inner.playback(video, now, ttl, kind)
    }
}

/// The single manager of the run's own scope.
pub struct Owner;
impl Authorization for Owner {
    async fn check(
        &self,
        actor: &Reference,
        scope: &Scope,
        _action: Action,
    ) -> Result<Permission, MediaError> {
        if actor.as_str() != "live-check" || scope.tenant.as_str() != "live-check" {
            return Err(MediaError::Denied);
        }
        Permission::until(SystemClock.now()?.saturating_add(600))
    }
}
