//! Repair of an audit file whose last append a crash cut short.

use super::{
    DIGEST_HEX_BYTES, DurableAuditError, DurableAuditRecord, DurableAuditRepair,
    FRAME_PREFIX_BYTES, LENGTH_HEX_BYTES, MAX_AI_AUDIT_BYTES, MAX_AI_AUDIT_RECORD_BYTES, corrupt,
    decode_bytes, decode_frame, io_failure, validate_target,
};
use std::{
    fs::{File, OpenOptions},
    io::{ErrorKind, Read, Seek, SeekFrom, Write},
    path::Path,
};

/// The longest frame with its newline, so the most one append can leave.
const MAX_TAIL_BYTES: usize = FRAME_PREFIX_BYTES + MAX_AI_AUDIT_RECORD_BYTES + 1;

/// What the end of a file needs.
#[derive(Debug, Eq, PartialEq)]
enum Repair {
    /// Drop everything from this offset on.
    Cut(usize),
    /// Put the newline of an intact last record at this offset, and end there.
    EndRecord(usize),
}

/// Repairs the end of the file at `path` (see [`plan`]) and returns what it
/// changed. A missing file has nothing to repair.
pub(crate) fn discard_torn_tail<E: DurableAuditRecord>(
    path: &Path,
) -> Result<DurableAuditRepair, DurableAuditError> {
    validate_target(path)?;
    let mut file = match open_alone(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => {
            return Ok(DurableAuditRepair::NotNeeded);
        }
        opened => opened.map_err(|error| open_failure(&error))?,
    };
    lock_alone(&file)?;
    if !metadata(&file)?.is_file() {
        return Err(DurableAuditError::UnsafeFileType);
    }
    let mut bytes = Vec::new();
    (&mut file)
        .take(MAX_AI_AUDIT_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| io_failure("read", &error))?;
    if bytes.len() as u64 > MAX_AI_AUDIT_BYTES {
        return Err(DurableAuditError::CapacityExceeded);
    }
    let (end, repaired) = match plan::<E>(&bytes)? {
        Repair::Cut(end) if end == bytes.len() => return Ok(DurableAuditRepair::NotNeeded),
        Repair::Cut(end) => {
            let bytes = (bytes.len() - end) as u64;
            (end, DurableAuditRepair::UnfinishedRemoved { bytes })
        }
        Repair::EndRecord(newline) => (newline + 1, DurableAuditRepair::NewlineRestored),
    };
    // A trail of an earlier version takes no lock; notice what it added.
    if metadata(&file)?.len() != bytes.len() as u64 {
        return Err(DurableAuditError::ExternalModification);
    }
    if repaired == DurableAuditRepair::NewlineRestored {
        file.seek(SeekFrom::Start(end as u64 - 1))
            .and_then(|_| file.write_all(b"\n"))
            .map_err(|error| io_failure("write", &error))?;
    }
    file.set_len(end as u64)
        .and_then(|()| file.sync_all())
        .map_err(|error| io_failure("truncate", &error))?;
    Ok(repaired)
}

/// Finds the repair for the end of `bytes`, or refuses what a cut append
/// cannot explain.
///
/// Every complete part ends in a newline and holds no other, so the end in
/// question is what follows the last newline, and everything before it must
/// be valid. A crash leaves a beginning of one frame, zeros where the file
/// system had already grown the file, or both.
fn plan<E: DurableAuditRecord>(bytes: &[u8]) -> Result<Repair, DurableAuditError> {
    let Some(newline) = bytes.iter().rposition(|byte| *byte == b'\n') else {
        // The crash interrupted the creation of the file.
        return if bytes.len() <= E::MAGIC.len() && E::MAGIC.starts_with(without_zeros(bytes)) {
            Ok(Repair::Cut(0))
        } else {
            Err(corrupt(0, "unsupported or missing header"))
        };
    };
    let start = newline + 1;
    let record = decode_bytes::<E>(&bytes[..start])?.len() + 1;
    let tail = &bytes[start..];
    if tail.len() <= MAX_TAIL_BYTES {
        if let Some(length) = whole_frame::<E>(tail, record) {
            return Ok(Repair::EndRecord(start + length));
        }
        if is_cut_frame(without_zeros(tail)) {
            return Ok(Repair::Cut(start));
        }
    }
    Err(corrupt(record, "not an unfinished record"))
}

/// The length of the valid frame that `tail` starts with, when only its
/// newline is missing or damaged: nothing, one byte or zeros follow it.
fn whole_frame<E: DurableAuditRecord>(tail: &[u8], record: usize) -> Option<usize> {
    let length = frame_length(tail)?;
    decode_frame::<E>(tail.get(..length)?, record).ok()?;
    let rest = &tail[length..];
    (rest.len() <= 1 || without_zeros(rest).is_empty()).then_some(length)
}

/// Whether `written` is a beginning of a frame that stops before its end.
fn is_cut_frame(written: &[u8]) -> bool {
    let header =
        written
            .iter()
            .take(FRAME_PREFIX_BYTES)
            .enumerate()
            .all(|(index, byte)| match index {
                LENGTH_HEX_BYTES | SECOND_SEPARATOR => *byte == b':',
                _ => matches!(byte, b'0'..=b'9' | b'a'..=b'f'),
            });
    if !header {
        return false;
    }
    if written.len() < LENGTH_HEX_BYTES {
        return true;
    }
    let payload = written.get(FRAME_PREFIX_BYTES..).unwrap_or_default();
    // JSON escapes control characters, and only the last character is cut.
    let text = match std::str::from_utf8(payload) {
        Ok(_) => true,
        Err(error) => error.error_len().is_none(),
    };
    text && payload.iter().all(|byte| *byte >= b' ')
        && frame_length(written).is_some_and(|length| written.len() < length)
}

const SECOND_SEPARATOR: usize = LENGTH_HEX_BYTES + 1 + DIGEST_HEX_BYTES;

/// The length of a frame without its newline, from the length it starts with.
fn frame_length(frame: &[u8]) -> Option<usize> {
    let digits = std::str::from_utf8(frame.get(..LENGTH_HEX_BYTES)?).ok()?;
    let payload = usize::from_str_radix(digits, 16).ok()?;
    (payload <= MAX_AI_AUDIT_RECORD_BYTES).then_some(FRAME_PREFIX_BYTES + payload)
}

fn without_zeros(bytes: &[u8]) -> &[u8] {
    let written = bytes.iter().rposition(|byte| *byte != 0);
    &bytes[..written.map_or(0, |last| last + 1)]
}

fn metadata(file: &File) -> Result<std::fs::Metadata, DurableAuditError> {
    file.metadata()
        .map_err(|error| io_failure("metadata", &error))
}

/// Opens the file for the repair. On Windows the open itself fails while any
/// other handle can write to the file, and no such handle can be opened until
/// this one is closed; elsewhere [`lock_alone`] keeps trails out.
fn open_alone(path: &Path) -> std::io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        // As in `open_audit_file`: never through a link swapped in meanwhile.
        options.custom_flags(libc::O_NOFOLLOW);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt as _;
        const FILE_SHARE_READ: u32 = 1;
        options.share_mode(FILE_SHARE_READ);
    }
    options.open(path)
}

#[cfg(not(windows))]
pub(super) fn open_failure(error: &std::io::Error) -> DurableAuditError {
    io_failure("open", error)
}

#[cfg(windows)]
#[cfg_attr(mutants, mutants::skip)]
pub(super) fn open_failure(error: &std::io::Error) -> DurableAuditError {
    const ERROR_SHARING_VIOLATION: i32 = 32;
    if error.raw_os_error() == Some(ERROR_SHARING_VIOLATION) {
        return DurableAuditError::InUse;
    }
    io_failure("open", error)
}

/// Takes the lock that every open trail shares; see [`share_with_trails`].
/// A file system without locks cannot show that no trail is open, so there
/// the repair is refused.
#[cfg(not(windows))]
fn lock_alone(file: &File) -> Result<(), DurableAuditError> {
    file.try_lock().map_err(|error| match error {
        std::fs::TryLockError::WouldBlock => DurableAuditError::InUse,
        std::fs::TryLockError::Error(error) => io_failure("lock", &error),
    })
}

/// `open_alone` already excludes every other writer.
#[cfg(windows)]
#[cfg_attr(mutants, mutants::skip)]
fn lock_alone(_file: &File) -> Result<(), DurableAuditError> {
    Ok(())
}

/// Marks the file as used by a trail until its last handle is closed, so a
/// repair refuses to touch it. Trails share the lock: two of them can open
/// one file, as before. A file system without locks changes nothing for a
/// trail.
#[cfg(not(windows))]
pub(super) fn share_with_trails(file: &File) -> Result<(), DurableAuditError> {
    match file.try_lock_shared() {
        Err(std::fs::TryLockError::WouldBlock) => Err(DurableAuditError::InUse),
        Ok(()) | Err(std::fs::TryLockError::Error(_)) => Ok(()),
    }
}

/// A Windows lock would refuse the trail's own writes; there the open modes
/// keep a trail and a repair apart.
#[cfg(windows)]
#[cfg_attr(mutants, mutants::skip)]
pub(super) fn share_with_trails(_file: &File) -> Result<(), DurableAuditError> {
    Ok(())
}

#[cfg(test)]
#[path = "durable_audit_tail_tests.rs"]
mod tests;
