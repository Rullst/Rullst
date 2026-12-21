//! The environment variables of the live check. Values are read once, kept
//! in memory and never printed; only whether each one is set is reported.
use rullst_media::{bunny::*, *};
use std::{path::PathBuf, time::Duration};

pub const GUARD: &str = "RULLST_BUNNY_LIVE_TEST";
pub const MODE: &str = "RULLST_BUNNY_MODE";
pub const LIBRARY: &str = "RULLST_BUNNY_LIBRARY_ID";
pub const API_KEY: &str = "RULLST_BUNNY_API_KEY";
pub const READ_ONLY_KEY: &str = "RULLST_BUNNY_READ_ONLY_KEY";
pub const EMBED_KEY: &str = "RULLST_BUNNY_EMBED_TOKEN_KEY";
pub const CDN_KEY: &str = "RULLST_BUNNY_CDN_TOKEN_KEY";
pub const CDN_HOST: &str = "RULLST_BUNNY_CDN_HOST";
pub const TIMEOUT: &str = "RULLST_BUNNY_OPERATION_TIMEOUT_SECS";
pub const DEADLINE: &str = "RULLST_BUNNY_PROCESSING_DEADLINE_SECS";
pub const VIDEO_FILE: &str = "RULLST_BUNNY_LIVE_VIDEO";

const ALL: [&str; 11] = [
    GUARD,
    MODE,
    LIBRARY,
    API_KEY,
    READ_ONLY_KEY,
    EMBED_KEY,
    CDN_KEY,
    CDN_HOST,
    TIMEOUT,
    DEADLINE,
    VIDEO_FILE,
];
/// The variables only complete credentials need.
const DELIVERY: [&str; 4] = [READ_ONLY_KEY, EMBED_KEY, CDN_KEY, CDN_HOST];

pub struct Settings {
    /// Complete credentials (playback grants); otherwise upload-only.
    pub full: bool,
    pub config: BunnyConfig,
    /// `<zone>.b-cdn.net`, empty for upload-only credentials.
    pub cdn_host: String,
    pub timeout: Duration,
    pub deadline: Duration,
    pub video_file: Option<PathBuf>,
}

fn value(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.trim().is_empty())
}

/// Prints, to stderr, whether each variable is set; never a value.
pub fn print_presence() {
    for name in ALL {
        let state = if value(name).is_some() {
            "set"
        } else {
            "not set"
        };
        eprintln!("  {name}: {state}");
    }
}

fn seconds(
    name: &str,
    default: u64,
    range: std::ops::RangeInclusive<u64>,
) -> Result<Duration, String> {
    let Some(raw) = value(name) else {
        return Ok(Duration::from_secs(default));
    };
    match raw.trim().parse::<u64>() {
        Ok(n) if range.contains(&n) => Ok(Duration::from_secs(n)),
        _ => Err(format!(
            "{name} must be a whole number of seconds from {} to {}",
            range.start(),
            range.end()
        )),
    }
}

fn required(name: &str) -> Result<String, String> {
    value(name).ok_or_else(|| format!("{name} is not set"))
}

/// Reads and checks every variable before anything touches the network.
pub fn load() -> Result<Settings, String> {
    if value(GUARD).as_deref() != Some("1") {
        return Err(format!(
            "{GUARD}=1 is required: this check creates, uploads and deletes a video in a real Bunny Stream library"
        ));
    }
    let full = match value(MODE).as_deref() {
        Some("full") => true,
        Some("upload-only") => false,
        _ => return Err(format!("{MODE} must be `full` or `upload-only`")),
    };
    let library = required(LIBRARY)?
        .trim()
        .parse::<i64>()
        .ok()
        .and_then(|n| LibraryId::new(n).ok())
        .ok_or_else(|| format!("{LIBRARY} must be the numeric id of the test library"))?;
    let api = required(API_KEY)?;
    if let Some(name) = DELIVERY.iter().find(|name| !full && value(name).is_some()) {
        return Err(format!(
            "{name} is set, but {MODE}=upload-only uses only the API key"
        ));
    }
    let environment =
        Reference::new("bunny-live-check").map_err(|_| "internal reference refused".to_owned())?;
    let refused = |_| {
        "the Bunny configuration was refused: each key needs 16 to 512 visible ASCII characters \
         and must not start with `mock_` or `fixture_`, and the CDN host must be `<zone>.b-cdn.net`"
            .to_owned()
    };
    let (config, cdn_host) = if full {
        let cdn_host = required(CDN_HOST)?.trim().to_owned();
        let credentials = BunnyCredentials::new(
            api,
            required(READ_ONLY_KEY)?,
            required(EMBED_KEY)?,
            required(CDN_KEY)?,
        )
        .map_err(refused)?;
        // The run checks this assertion: unsigned and tampered playback URLs
        // must be refused.
        let delivery = PrivateDelivery::configured(true, true, true).map_err(refused)?;
        let config = BunnyConfig::new(
            library,
            environment,
            cdn_host.clone(),
            credentials,
            delivery,
        )
        .map_err(refused)?;
        (config, cdn_host)
    } else {
        let credentials = BunnyCredentials::upload_only(api).map_err(refused)?;
        let config =
            BunnyConfig::upload_only(library, environment, credentials).map_err(refused)?;
        (config, String::new())
    };
    Ok(Settings {
        full,
        config,
        cdn_host,
        timeout: seconds(TIMEOUT, 20, 5..=120)?,
        deadline: seconds(DEADLINE, 900, 60..=3600)?,
        video_file: value(VIDEO_FILE).map(PathBuf::from),
    })
}
