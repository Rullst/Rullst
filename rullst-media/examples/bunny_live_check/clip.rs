//! The short video the check uploads: a clip generated with `ffmpeg` at run
//! time (FFmpeg's synthetic `testsrc` pattern, 3 seconds, 320x240, no
//! audio), or a file named by `RULLST_BUNNY_LIVE_VIDEO`. No video file is
//! committed to the repository.
use crate::settings::VIDEO_FILE;
use std::{io::ErrorKind, path::Path, process::Command};

/// Largest supplied clip, so a mistaken path cannot upload a large file.
const MAX_BYTES: u64 = 50 * 1024 * 1024;

pub struct Clip {
    pub bytes: Vec<u8>,
    pub mime: &'static str,
    /// How the clip was obtained, for the report.
    pub origin: String,
}

pub fn prepare(dir: &Path, supplied: Option<&Path>) -> Result<Clip, String> {
    if let Some(path) = supplied {
        return supplied_clip(path);
    }
    let out = dir.join("clip.mp4");
    for (encoder, codec) in [("libx264", "H.264"), ("mpeg4", "MPEG-4 Part 2")] {
        let status = Command::new("ffmpeg")
            .args(["-hide_banner", "-loglevel", "error", "-nostdin", "-y"])
            .args([
                "-f",
                "lavfi",
                "-i",
                "testsrc=duration=3:size=320x240:rate=25",
            ])
            .args(["-c:v", encoder, "-pix_fmt", "yuv420p", "-an"])
            .args(["-movflags", "+faststart"])
            .arg(&out)
            .status();
        match status {
            Err(error) if error.kind() == ErrorKind::NotFound => {
                return Err(format!(
                    "ffmpeg was not found: install it, or set {VIDEO_FILE} to a short MP4, WebM or QuickTime clip"
                ));
            }
            Ok(status) if status.success() => {
                let bytes = std::fs::read(&out).map_err(|_| "the generated clip cannot be read")?;
                let origin = format!(
                    "generated with ffmpeg ({codec}, 3 s, 320x240, {} KiB)",
                    bytes.len().div_ceil(1024)
                );
                return Ok(Clip {
                    bytes,
                    mime: "video/mp4",
                    origin,
                });
            }
            _ => continue,
        }
    }
    Err(format!(
        "ffmpeg could not encode a test clip with libx264 or mpeg4; set {VIDEO_FILE} to a short clip"
    ))
}

fn supplied_clip(path: &Path) -> Result<Clip, String> {
    let unreadable = || format!("{VIDEO_FILE} does not name a readable file");
    let length = std::fs::metadata(path).map_err(|_| unreadable())?.len();
    if length == 0 || length > MAX_BYTES {
        return Err(format!("{VIDEO_FILE} must be a clip of 1 byte to 50 MiB"));
    }
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    let mime = match extension.as_deref() {
        Some("mp4") => "video/mp4",
        Some("webm") => "video/webm",
        Some("mov") => "video/quicktime",
        _ => return Err(format!("{VIDEO_FILE} must end in .mp4, .webm or .mov")),
    };
    let bytes = std::fs::read(path).map_err(|_| unreadable())?;
    let origin = format!("supplied file ({mime}, {} KiB)", bytes.len().div_ceil(1024));
    Ok(Clip {
        bytes,
        mime,
        origin,
    })
}
