//! The run's setup and lifecycle steps: listing, create, upload, processing,
//! delete and cleanup. Each step goes through `MediaService`, the path an
//! application uses, with the configured operation timeout.
use crate::{
    clip::Clip,
    provider::{Live, Owner, Shared},
    report::{Outcome, Report, seconds},
    settings::Settings,
    tus,
};
use reqwest::{Client, redirect::Policy};
use rullst_media::{bunny::BunnyStream, sqlite::*, *};
use std::{
    path::Path,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

/// How much longer than the operation timeout the slow update is held back.
pub const HOLD_MARGIN: Duration = Duration::from_secs(3);
/// Time between two processing refreshes.
const POLL: Duration = Duration::from_secs(10);

pub type Service = MediaService<Shared, SystemClock>;

pub struct Run {
    pub full: bool,
    pub cdn_host: String,
    pub timeout: Duration,
    deadline: Duration,
    pub live: Arc<Live>,
    pub main: Service,
    /// A service whose timeout outlasts the slow update, when one fits.
    pub long: Option<Service>,
    pub client: Client,
    clip: Clip,
    pub report: Report,
    pub auth: Owner,
    pub actor: Reference,
    pub scope: Scope,
    pub id: Reference,
    pub title: String,
    pub video: Option<VideoId>,
    pub processing: Option<Processing>,
    pub mp4_720p: bool,
    created: bool,
    gone: bool,
}

/// A typed result without the asset, whose debug output holds identifiers.
pub fn outcome<T>(result: &Result<T, MediaError>) -> String {
    match result {
        Ok(_) => "Ok".into(),
        Err(error) => format!("MediaError::{error:?}"),
    }
}

impl Run {
    pub async fn start(settings: Settings, dir: &Path, clip: Clip) -> Result<Self, String> {
        let provider = BunnyStream::new(settings.config)
            .map_err(|_| "the Bunny Stream adapter refused the configuration")?;
        if provider.binding().mode != ProviderMode::RemoteUnvalidated {
            return Err(
                "a `mock_` key selects the offline mock; use the test library's keys".into(),
            );
        }
        let binding = provider.binding();
        let live = Arc::new(Live {
            inner: provider,
            update_delay: Mutex::new(Duration::ZERO),
        });
        let refused = |e: MediaError| format!("local store refused: MediaError::{e:?}");
        let config = StoreConfig::production(binding, 10).map_err(refused)?;
        let store = SqliteMedia::initialize(dir.join("media.sqlite"), config, SystemClock)
            .await
            .map_err(refused)?;
        let main = MediaService::new(Shared(live.clone()), store.clone())
            .and_then(|s| s.with_operation_timeout(settings.timeout))
            .map_err(refused)?;
        let long_timeout = settings.timeout + HOLD_MARGIN + Duration::from_secs(20);
        let long = MediaService::new(Shared(live.clone()), store)
            .and_then(|s| s.with_operation_timeout(long_timeout))
            .ok();
        let client = Client::builder()
            .no_proxy()
            .redirect(Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .user_agent("rullst-media-live-check")
            .build()
            .map_err(|_| "the HTTP client could not be built")?;
        let unix = SystemClock.now().map_err(refused)?;
        Ok(Self {
            full: settings.full,
            cdn_host: settings.cdn_host,
            timeout: settings.timeout,
            deadline: settings.deadline,
            live,
            main,
            long,
            client,
            clip,
            report: Report::new(),
            auth: Owner,
            actor: Reference::new("live-check").map_err(refused)?,
            scope: Scope::new("live-check", "live-check").map_err(refused)?,
            id: Reference::new("live-check-video").map_err(refused)?,
            title: format!("Rullst live check {unix}"),
            video: None,
            processing: None,
            mp4_720p: false,
            created: false,
            gone: false,
        })
    }

    pub fn header(&self) -> Vec<String> {
        vec![
            format!(
                "Credentials: {}",
                if self.full {
                    "complete (API, read-only, embed token and CDN token keys)"
                } else {
                    "upload-only (API key)"
                }
            ),
            format!("Operation timeout: {}", seconds(self.timeout)),
            format!("Processing deadline: {}", seconds(self.deadline)),
            format!("Test clip: {}", self.clip.origin),
        ]
    }

    pub async fn all(&mut self) {
        if self.listing().await && self.create().await {
            let playable = self.upload().await && self.wait_processing().await;
            self.playback(playable).await;
            self.slow_update().await;
            self.delete().await;
        }
        self.cleanup().await;
        self.report.notes.push(
            "Notifications (webhooks): they need a public HTTPS endpoint, which this check does not open."
                .into(),
        );
        if !self.full {
            self.report
                .notes
                .push("Playback URLs: upload-only credentials cannot sign them.".into());
        }
        self.report.notes.push(
            "Resuming an interrupted upload, uploads of more than one chunk (1 MiB), DRM and CDN caching."
                .into(),
        );
    }

    pub async fn revision(&self) -> Result<i64, MediaError> {
        let asset = self
            .main
            .get(&self.auth, &self.actor, &self.scope, &self.id)
            .await?;
        Ok(asset.revision)
    }

    async fn listing(&mut self) -> bool {
        let started = Instant::now();
        let result = match ListQuery::new(1, 10) {
            Ok(query) => self.live.inner.list(&query).await.map(|_| ()),
            Err(error) => Err(error),
        };
        let ok = result.is_ok();
        let (outcome, detail) = if ok {
            (
                Outcome::Pass,
                "first library page read with the API key".into(),
            )
        } else {
            (Outcome::Fail, outcome(&result))
        };
        self.report
            .record("Credentials and library listing", outcome, started, detail);
        ok
    }

    async fn create(&mut self) -> bool {
        let started = Instant::now();
        self.created = true;
        let result = match Metadata::new(&self.title, "Created by the rullst-media live check.") {
            Ok(metadata) => {
                self.main
                    .create(&self.auth, &self.actor, &self.scope, &self.id, metadata)
                    .await
            }
            Err(error) => Err(error),
        };
        // Bind the video id even when the metadata update failed after it.
        if let Ok(asset) = self
            .main
            .get(&self.auth, &self.actor, &self.scope, &self.id)
            .await
        {
            self.video = asset.video;
        }
        if let Some(video) = &self.video {
            eprintln!(
                "Created video {} in the test library; if this run stops before cleanup, delete it by hand.",
                video.as_str()
            );
        }
        let ok = result.is_ok();
        let outcome_kind = if ok { Outcome::Pass } else { Outcome::Fail };
        let detail = format!("create and metadata update: {}", outcome(&result));
        self.report
            .record("Create video", outcome_kind, started, detail);
        ok
    }

    async fn upload(&mut self) -> bool {
        let started = Instant::now();
        let grant = self
            .main
            .upload(&self.auth, &self.actor, &self.scope, &self.id, 900)
            .await;
        let grant = match grant {
            Ok(grant) => grant,
            Err(error) => {
                let detail = outcome(&Err::<(), _>(error));
                self.report
                    .record("Upload grant", Outcome::Fail, started, detail);
                return false;
            }
        };
        self.report.record(
            "Upload grant",
            Outcome::Pass,
            started,
            "TUS grant issued (900 s)",
        );
        let started = Instant::now();
        let result = tus::upload(
            &self.client,
            &grant,
            &self.title,
            self.clip.mime,
            &self.clip.bytes,
        )
        .await;
        match result {
            Ok(statuses) => {
                let codes: Vec<String> = statuses.iter().map(|c| format!("HTTP {c}")).collect();
                let detail = format!("create, offset read, chunk: {}", codes.join(", "));
                self.report
                    .record("TUS upload", Outcome::Pass, started, detail);
                true
            }
            Err(reason) => {
                self.report
                    .record("TUS upload", Outcome::Fail, started, reason);
                false
            }
        }
    }

    /// Refreshes until the video is `Ready`, or the deadline passes; a video
    /// that is only `Playable` (just-in-time encoding) at the deadline passes.
    async fn wait_processing(&mut self) -> bool {
        let started = Instant::now();
        let (mut refreshes, mut errors, mut slowest) = (0u32, 0u32, Duration::ZERO);
        let mut last = String::from("no refresh");
        while started.elapsed() < self.deadline {
            tokio::time::sleep(POLL).await;
            let call = Instant::now();
            let result = match self.revision().await {
                Ok(revision) => {
                    self.main
                        .refresh(&self.auth, &self.actor, &self.scope, &self.id, revision)
                        .await
                }
                Err(error) => Err(error),
            };
            slowest = slowest.max(call.elapsed());
            match result {
                Ok(asset) => {
                    refreshes += 1;
                    self.processing = Some(asset.processing);
                    self.mp4_720p = asset.mp4_720p;
                    last = format!("{:?}", asset.processing);
                    if asset.processing == Processing::Ready
                        || asset.processing == Processing::Failed
                    {
                        break;
                    }
                }
                Err(error) => {
                    errors += 1;
                    last = format!("MediaError::{error:?}");
                }
            }
            eprintln!("  processing: {last} after {}", seconds(started.elapsed()));
        }
        let playable = self.processing.is_some_and(Processing::is_playable);
        let detail = format!(
            "{last} after {refreshes} refreshes, {errors} failed refreshes, slowest refresh {}",
            seconds(slowest)
        );
        let kind = if playable {
            Outcome::Pass
        } else {
            Outcome::Fail
        };
        self.report.record("Processing", kind, started, detail);
        playable
    }

    async fn delete(&mut self) {
        let started = Instant::now();
        let result = match self.revision().await {
            Ok(revision) => {
                self.main
                    .delete(&self.auth, &self.actor, &self.scope, &self.id, revision)
                    .await
            }
            Err(error) => Err(error),
        };
        let deleted = result
            .as_ref()
            .is_ok_and(|asset| asset.lifecycle == Lifecycle::Deleted);
        let kind = if deleted {
            Outcome::Pass
        } else {
            Outcome::Fail
        };
        self.report
            .record("Delete video", kind, started, outcome(&result));
        self.confirm_gone("Video is gone").await;
    }

    /// Reads the video back; Bunny must answer that it no longer exists.
    async fn confirm_gone(&mut self, name: &str) {
        let Some(video) = self.video.clone() else {
            return;
        };
        let started = Instant::now();
        let result = self.live.inner.get(&video).await;
        self.gone = matches!(result, Ok(None));
        let detail = match &result {
            Ok(None) => "the read answers that the video does not exist".into(),
            Ok(Some(_)) => "the video still exists".into(),
            Err(error) => format!("MediaError::{error:?}"),
        };
        let kind = if self.gone {
            Outcome::Pass
        } else {
            Outcome::Fail
        };
        self.report.record(name, kind, started, detail);
    }

    /// Deletes the video directly at Bunny when an earlier step left it.
    async fn cleanup(&mut self) {
        if self.gone {
            return;
        }
        match self.video.clone() {
            Some(video) => {
                let started = Instant::now();
                let result = self.live.inner.delete(&video).await;
                let kind = if result.is_ok() {
                    Outcome::Pass
                } else {
                    Outcome::Fail
                };
                self.report
                    .record("Cleanup delete", kind, started, outcome(&result));
                self.confirm_gone("Cleanup: video is gone").await;
                if !self.gone {
                    eprintln!(
                        "Video {} may still exist: delete it by hand in the Bunny dashboard.",
                        video.as_str()
                    );
                }
            }
            None if self.created => {
                eprintln!(
                    "No video id was bound. If the create reached Bunny, a video titled `rullst-video-...` \
                     is left in the test library: delete it by hand."
                );
            }
            None => {}
        }
    }

    pub async fn close(&self) {
        self.main.close().await;
        if let Some(long) = &self.long {
            long.close().await;
        }
    }
}
