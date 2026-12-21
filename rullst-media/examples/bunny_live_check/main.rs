//! Manual check of the Bunny Stream adapter against a real account. It is
//! never run by CI or `cargo test` (an example is only compiled there) and it
//! refuses to start without its environment variables.
//!
//! Use a dedicated test library. The check creates one video, uploads a short
//! clip to it, waits for processing, publishes it, fetches signed playback
//! URLs, holds one metadata update back past the operation timeout, and
//! deletes the video. The delete is attempted again directly at Bunny when an
//! earlier step failed, and the video id is printed to stderr when the video
//! is created, so a leftover can be deleted by hand.
//!
//! ```text
//! RULLST_BUNNY_LIVE_TEST=1 RULLST_BUNNY_MODE=full \
//! RULLST_BUNNY_LIBRARY_ID=... RULLST_BUNNY_API_KEY=... \
//! RULLST_BUNNY_READ_ONLY_KEY=... RULLST_BUNNY_EMBED_TOKEN_KEY=... \
//! RULLST_BUNNY_CDN_TOKEN_KEY=... RULLST_BUNNY_CDN_HOST=<zone>.b-cdn.net \
//! cargo run -p rullst-media --features bunny,sqlite --example bunny_live_check > report.md
//! ```
//!
//! Variables (values are never printed; only whether each one is set):
//!
//! - `RULLST_BUNNY_LIVE_TEST=1`: required, the guard against an accidental run.
//! - `RULLST_BUNNY_MODE`: `full` (`BunnyCredentials::new`, playback checks) or
//!   `upload-only` (`BunnyCredentials::upload_only`, which must refuse playback).
//! - `RULLST_BUNNY_LIBRARY_ID`: the numeric id of the test library.
//! - `RULLST_BUNNY_API_KEY`: the library's API key.
//! - `full` only: `RULLST_BUNNY_READ_ONLY_KEY` (the library's read-only API
//!   key, which verifies webhooks), `RULLST_BUNNY_EMBED_TOKEN_KEY` (embed view
//!   token authentication key), `RULLST_BUNNY_CDN_TOKEN_KEY` (the pull zone's
//!   token authentication key) and `RULLST_BUNNY_CDN_HOST` (`<zone>.b-cdn.net`).
//!   Embed and CDN token authentication must be enabled: the check expects
//!   unsigned and tampered URLs to be refused.
//! - Optional: `RULLST_BUNNY_OPERATION_TIMEOUT_SECS` (5 to 120, default 20),
//!   `RULLST_BUNNY_PROCESSING_DEADLINE_SECS` (60 to 3600, default 900) and
//!   `RULLST_BUNNY_LIVE_VIDEO` (a clip of at most 50 MiB to upload instead of
//!   one generated with `ffmpeg`).
//!
//! Progress goes to stderr. stdout receives only a Markdown report (date,
//! crate version, steps, results, timings, HTTP statuses or typed errors and
//! what was not exercised), without keys, URLs, library or video ids. The exit
//! status is 0 when every step passed, 1 when one failed and 2 when the check
//! refused to start (nothing was created then).
mod checks;
mod clip;
mod playback;
mod provider;
mod report;
mod settings;
mod steps;
mod tus;

use std::process::ExitCode;

#[tokio::main]
async fn main() -> ExitCode {
    eprintln!(
        "Bunny Stream live check, rullst-media {}",
        env!("CARGO_PKG_VERSION")
    );
    eprintln!(
        "Use a dedicated test library: one video is created, uploaded, published and deleted."
    );
    eprintln!("Environment:");
    settings::print_presence();
    let refuse = |reason: String| {
        eprintln!("Refused: {reason}");
        ExitCode::from(2)
    };
    let settings = match settings::load() {
        Ok(settings) => settings,
        Err(reason) => return refuse(reason),
    };
    let work = match tempfile::tempdir() {
        Ok(work) => work,
        Err(_) => return refuse("no temporary directory".into()),
    };
    let clip = match clip::prepare(work.path(), settings.video_file.as_deref()) {
        Ok(clip) => clip,
        Err(reason) => return refuse(reason),
    };
    let mut run = match steps::Run::start(settings, work.path(), clip).await {
        Ok(run) => run,
        Err(reason) => return refuse(reason),
    };
    run.all().await;
    println!("{}", run.report.render(&run.header()));
    let failed = run.report.failed();
    run.close().await;
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
