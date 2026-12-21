//! The parsed `.env` of the field-encryption settings, cached per thread.
//!
//! Each lookup still checks the file. One `metadata` call compares the file's
//! identity, size and timestamps with those of the cached copy, and the
//! process variables that the file's `$NAME`/`${NAME}` substitutions read
//! (dotenvy consults the process environment for them) are compared with
//! their values when the file was parsed. A file whose last change is less
//! than [`SETTLE_MARGIN`] older than the lookup is read but not cached, so an
//! edit within the file system's timestamp granularity cannot hide behind an
//! unchanged stamp. A missing file is an absent setting and drops the cached
//! copy; anything that is not a regular file, or a failed `metadata` call, is
//! read without the cache, which reports the errors the uncached lookup did.
//!
//! The cache is per thread, so lookups share no lock; each thread reads the
//! file once after it changes.

use super::PrivacyError;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, SystemTime};
use zeroize::Zeroizing;

/// Coarser than the timestamp granularity of common file systems (FAT
/// records modification times in 2-second steps).
const SETTLE_MARGIN: Duration = Duration::from_secs(2);

type Entries = HashMap<String, Zeroizing<String>>;
type Parsed = Rc<Result<Entries, PrivacyError>>;
type Substitutions = Vec<(String, Option<Zeroizing<String>>)>;

struct Cached {
    path: PathBuf,
    stamp: FileStamp,
    substitutions: Substitutions,
    parsed: Parsed,
}

thread_local! {
    static CACHE: RefCell<Option<Cached>> = const { RefCell::new(None) };
}

#[cfg(test)]
thread_local! {
    static READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The last `.env` entry for `name` at `path`.
pub(super) fn value(path: &Path, name: &str) -> Result<Option<String>, PrivacyError> {
    value_at(path, name, SystemTime::now())
}

fn value_at(path: &Path, name: &str, now: SystemTime) -> Result<Option<String>, PrivacyError> {
    let stamp = match std::fs::metadata(path) {
        Ok(metadata) if metadata.is_file() => FileStamp::new(path, &metadata),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return unreadable(&error),
        // Not a regular file (a device or pipe may give other content on
        // every open), or `metadata` failed: read without the cache.
        _ => None,
    };
    if let Some(parsed) = stamp.as_ref().and_then(|stamp| cached(path, stamp)) {
        return lookup(&parsed, name);
    }
    let content = match read(path) {
        Ok(content) => content,
        Err(error) => return unreadable(&error),
    };
    // Recorded before parsing: a variable changed in between leaves the copy
    // stale, never wrongly current.
    let substitutions = substitutions(&content);
    let parsed: Parsed = Rc::new(parse(&content));
    replace(
        stamp
            .filter(|stamp| stamp.settled(now))
            .map(|stamp| Cached {
                path: path.to_path_buf(),
                stamp,
                substitutions,
                parsed: Rc::clone(&parsed),
            }),
    );
    lookup(&parsed, name)
}

fn cached(path: &Path, stamp: &FileStamp) -> Option<Parsed> {
    CACHE
        .try_with(|cache| {
            let cache = cache.try_borrow().ok()?;
            let entry = cache.as_ref()?;
            (entry.path == path
                && entry.stamp == *stamp
                && substitutions_unchanged(&entry.substitutions))
            .then(|| Rc::clone(&entry.parsed))
        })
        .ok()
        .flatten()
}

fn replace(entry: Option<Cached>) {
    // Without the thread-local (thread teardown) the lookup goes uncached.
    let _ = CACHE.try_with(|cache| {
        if let Ok(mut cache) = cache.try_borrow_mut() {
            *cache = entry;
        }
    });
}

fn read(path: &Path) -> std::io::Result<Zeroizing<String>> {
    #[cfg(test)]
    READS.with(|reads| reads.set(reads.get() + 1));
    std::fs::read_to_string(path).map(Zeroizing::new)
}

/// A missing file is an absent setting and drops the cached copy; any other
/// failure is reported by kind, never with the path or content.
fn unreadable(error: &std::io::Error) -> Result<Option<String>, PrivacyError> {
    if error.kind() == std::io::ErrorKind::NotFound {
        replace(None);
        return Ok(None);
    }
    Err(PrivacyError::EnvError(format!(
        ".env could not be read: {}",
        error.kind()
    )))
}

/// Every entry, the last one winning. Errors name the failing entry, never
/// content: dotenvy's own parse error embeds the unparsed remainder.
fn parse(content: &str) -> Result<Entries, PrivacyError> {
    let mut entries = Entries::new();
    for (index, entry) in dotenvy::from_read_iter(content.as_bytes()).enumerate() {
        let (key, value) = entry.map_err(|error| {
            PrivacyError::EnvError(match error {
                dotenvy::Error::LineParse(..) => {
                    format!("invalid .env syntax in entry {}", index + 1)
                }
                _ => "invalid .env file".to_string(),
            })
        })?;
        entries.insert(key, Zeroizing::new(value));
    }
    Ok(entries)
}

fn lookup(
    parsed: &Result<Entries, PrivacyError>,
    name: &str,
) -> Result<Option<String>, PrivacyError> {
    match parsed {
        Ok(entries) => Ok(entries.get(name).map(|value| value.as_str().to_owned())),
        Err(error) => Err(error.clone()),
    }
}

/// The process variables `content` may substitute, with their current
/// values. dotenvy substitutes `${NAME}` (up to `}`) and `$NAME` (a run of
/// alphanumeric characters); every `$` is followed here, quoted or escaped
/// alike, so the list holds at least the names dotenvy reads.
fn substitutions(content: &str) -> Substitutions {
    let mut names: Vec<&str> = Vec::new();
    let mut rest = content;
    while let Some(dollar) = rest.find('$') {
        rest = &rest[dollar + 1..];
        let name = match rest.strip_prefix('{') {
            Some(block) => block.find('}').map_or(block, |end| &block[..end]),
            None => rest
                .find(|character: char| !character.is_alphanumeric())
                .map_or(rest, |end| &rest[..end]),
        };
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
        .into_iter()
        .map(|name| {
            (
                name.to_owned(),
                std::env::var(name).ok().map(Zeroizing::new),
            )
        })
        .collect()
}

fn substitutions_unchanged(substitutions: &Substitutions) -> bool {
    substitutions.iter().all(|(name, recorded)| {
        std::env::var(name).ok().as_deref() == recorded.as_ref().map(|value| value.as_str())
    })
}

/// What `metadata` says about one version of the file.
#[derive(Clone, Debug, PartialEq, Eq)]
struct FileStamp {
    len: u64,
    modified: SystemTime,
    /// The inode change time on Unix (which no write can preserve), the
    /// creation time elsewhere.
    changed: Option<SystemTime>,
    identity: Identity,
}

#[cfg(unix)]
type Identity = (u64, u64);
#[cfg(not(unix))]
type Identity = PathBuf;

impl FileStamp {
    fn new(path: &Path, metadata: &std::fs::Metadata) -> Option<Self> {
        let changed = changed(metadata);
        // On Unix the change time is what catches a write that keeps the
        // size and restores the modification time.
        if cfg!(unix) && changed.is_none() {
            return None;
        }
        Some(Self {
            len: metadata.len(),
            modified: metadata.modified().ok()?,
            changed,
            identity: identity(path, metadata)?,
        })
    }

    /// Whether the file's last change is at least [`SETTLE_MARGIN`] before
    /// `now`, so a later write gets a different timestamp.
    fn settled(&self, now: SystemTime) -> bool {
        let newest = self
            .changed
            .map_or(self.modified, |changed| changed.max(self.modified));
        newest
            .checked_add(SETTLE_MARGIN)
            .is_some_and(|settled_at| settled_at <= now)
    }
}

#[cfg(unix)]
fn changed(metadata: &std::fs::Metadata) -> Option<SystemTime> {
    use std::os::unix::fs::MetadataExt;
    let seconds = u64::try_from(metadata.ctime()).ok()?;
    let nanoseconds = u32::try_from(metadata.ctime_nsec()).ok()?;
    SystemTime::UNIX_EPOCH.checked_add(Duration::new(seconds, nanoseconds))
}

// Not compiled on Linux, where the mutation gate runs.
#[cfg(not(unix))]
#[cfg_attr(test, mutants::skip)]
fn changed(metadata: &std::fs::Metadata) -> Option<SystemTime> {
    metadata.created().ok()
}

#[cfg(unix)]
fn identity(_path: &Path, metadata: &std::fs::Metadata) -> Option<Identity> {
    use std::os::unix::fs::MetadataExt;
    Some((metadata.dev(), metadata.ino()))
}

/// `./.env` names another file after the working directory changes. Not
/// compiled on Linux, where the mutation gate runs.
#[cfg(not(unix))]
#[cfg_attr(test, mutants::skip)]
fn identity(path: &Path, _metadata: &std::fs::Metadata) -> Option<Identity> {
    std::path::absolute(path).ok()
}

#[cfg(test)]
mod tests;
