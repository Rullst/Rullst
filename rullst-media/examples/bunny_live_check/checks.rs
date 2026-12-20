//! Publication and playback, and the slow metadata update that shows the
//! operation timeout at work.
use crate::{
    playback::{opened, refused, status, tampered},
    report::{Outcome, seconds},
    steps::{HOLD_MARGIN, Run, outcome},
};
use rullst_media::*;
use std::time::{Duration, Instant};

/// Longest wait for the lease of the interrupted update to run out.
const LEASE_WAIT: Duration = Duration::from_secs(240);

impl Run {
    fn row(&mut self, name: &str, (ok, detail): (bool, String), started: Instant) {
        let kind = if ok { Outcome::Pass } else { Outcome::Fail };
        self.report.record(name, kind, started, detail);
    }

    fn skip(&mut self, name: &str, reason: &str) {
        self.report
            .record(name, Outcome::Skip, Instant::now(), reason);
    }

    async fn grant(&self, kind: PlaybackKind) -> Result<PlaybackGrant, MediaError> {
        self.main
            .playback(&self.auth, &self.actor, &self.scope, &self.id, 300, kind)
            .await
    }

    pub async fn playback(&mut self, playable: bool) {
        if !playable {
            self.skip("Publish and playback", "the video never became playable");
            return;
        }
        let started = Instant::now();
        let result = match self.revision().await {
            Ok(revision) => {
                self.main
                    .publish(&self.auth, &self.actor, &self.scope, &self.id, revision)
                    .await
            }
            Err(error) => Err(error),
        };
        let published = result.as_ref().is_ok_and(|asset| asset.published);
        self.row("Publish", (published, outcome(&result)), started);
        if !published {
            return;
        }
        let started = Instant::now();
        let embed = self.grant(PlaybackKind::Embed).await;
        if !self.full {
            let unsupported = matches!(embed, Err(MediaError::Unsupported));
            let detail = format!(
                "{} (upload-only credentials sign no playback)",
                outcome(&embed)
            );
            self.row("Playback grant refused", (unsupported, detail), started);
            return;
        }
        let Ok(embed) = embed else {
            self.row("Embed grant", (false, outcome(&embed)), started);
            return;
        };
        let url = embed.expose_url().to_owned();
        self.fetches(
            "Embed",
            &url,
            "token=",
            url.split('?').next().map(str::to_owned),
            false,
        )
        .await;
        if self.processing != Some(Processing::Ready) {
            self.skip(
                "HLS and MP4",
                "the video was only Playable (just-in-time encoding)",
            );
            return;
        }
        let started = Instant::now();
        match self.grant(PlaybackKind::Hls).await {
            Ok(grant) => {
                let url = grant.expose_url().to_owned();
                let unsigned = self.video.as_ref().map(|video| {
                    format!("https://{}/{}/playlist.m3u8", self.cdn_host, video.as_str())
                });
                self.fetches("HLS playlist", &url, "bcdn_token=HS256-", unsigned, false)
                    .await;
            }
            Err(error) => self.row("HLS grant", (false, outcome(&Err::<(), _>(error))), started),
        }
        if !self.mp4_720p {
            self.skip(
                "MP4 720p",
                "the library's MP4 fallback is off for this video",
            );
            return;
        }
        let started = Instant::now();
        match self.grant(PlaybackKind::Mp4_720p).await {
            Ok(grant) => {
                let url = grant.expose_url().to_owned();
                let unsigned = url.split('?').next().map(str::to_owned);
                self.fetches("MP4 720p", &url, "token=HS256-", unsigned, true)
                    .await;
            }
            Err(error) => self.row("MP4 grant", (false, outcome(&Err::<(), _>(error))), started),
        }
    }

    /// The signed URL must open; tampered and unsigned copies must be refused.
    async fn fetches(
        &mut self,
        name: &str,
        url: &str,
        marker: &str,
        unsigned: Option<String>,
        range: bool,
    ) {
        let started = Instant::now();
        let signed = opened(&status(&self.client, url, range).await);
        let signed_opened = signed.0;
        self.row(&format!("{name}: signed URL"), signed, started);
        if !signed_opened {
            // A refusal of a URL that never worked proves nothing.
            self.skip(
                &format!("{name}: tampered and unsigned"),
                "the signed URL did not open",
            );
            return;
        }
        let started = Instant::now();
        let result = match tampered(url, marker) {
            Some(changed) => refused(&status(&self.client, &changed, range).await),
            None => (false, "no token in the signed URL".into()),
        };
        self.row(&format!("{name}: tampered token"), result, started);
        let started = Instant::now();
        let result = match unsigned {
            Some(unsigned) => refused(&status(&self.client, &unsigned, range).await),
            None => (false, "no unsigned form".into()),
        };
        self.row(&format!("{name}: without token"), result, started);
    }

    /// Holds one metadata update back for longer than the operation timeout:
    /// the call must end with `Uncertain` at the timeout, before the update is
    /// sent. After the interrupted call's lease, a service with a longer
    /// timeout drives the same journaled update to completion.
    pub async fn slow_update(&mut self) {
        let Some(hold) = self.timeout.checked_add(HOLD_MARGIN) else {
            return;
        };
        let renamed = match Metadata::new(
            format!("{} (renamed)", self.title),
            "Renamed by the live check.",
        ) {
            Ok(metadata) => metadata,
            Err(_) => return,
        };
        self.live.set_delay(hold);
        let started = Instant::now();
        let result = match self.revision().await {
            Ok(revision) => {
                self.main
                    .update(
                        &self.auth,
                        &self.actor,
                        &self.scope,
                        &self.id,
                        revision,
                        renamed.clone(),
                    )
                    .await
            }
            Err(error) => Err(error),
        };
        let elapsed = started.elapsed();
        let cut = matches!(result, Err(MediaError::Uncertain))
            && elapsed >= self.timeout
            && elapsed < hold;
        let detail = format!(
            "{} after {}; the update was held back {} before being sent",
            outcome(&result),
            seconds(elapsed),
            seconds(hold)
        );
        self.row("Slow update ends at the timeout", (cut, detail), started);
        let Some(long) = &self.long else {
            self.live.set_delay(Duration::ZERO);
            self.skip(
                "Slow update finishes with a longer timeout",
                "no longer timeout fits in 120 s",
            );
            return;
        };
        let long_timeout = long.operation_timeout();
        let started = Instant::now();
        eprintln!("  waiting for the lease of the interrupted update to run out");
        let mut result = Err(MediaError::Busy);
        let mut last_call = Duration::ZERO;
        while started.elapsed() < LEASE_WAIT {
            let call = Instant::now();
            result = long
                .reconcile(&self.auth, &self.actor, &self.scope, &self.id)
                .await;
            last_call = call.elapsed();
            if !matches!(result, Err(MediaError::Busy)) {
                break;
            }
            tokio::time::sleep(Duration::from_secs(5)).await;
        }
        self.live.set_delay(Duration::ZERO);
        let finished = result
            .as_ref()
            .is_ok_and(|asset| !asset.pending && asset.metadata.title() == renamed.title());
        let detail = format!(
            "{} in {} with a {} timeout, after the lease ran out",
            outcome(&result),
            seconds(last_call),
            seconds(long_timeout)
        );
        self.row(
            "Slow update finishes with a longer timeout",
            (finished, detail),
            started,
        );
    }
}
