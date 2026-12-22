//! Repair of an audit file whose last append a crash cut short.

use super::{
    DurableAuditError, DurableAuditRecord, MAX_AI_AUDIT_BYTES, corrupt, decode_bytes, io_failure,
    validate_target,
};
use std::{
    fs::{File, OpenOptions},
    io::{ErrorKind, Read},
    path::Path,
};

/// Removes what follows the last complete frame and returns how many bytes
/// that was; see [`torn_from`]. A missing file has nothing to remove.
pub(crate) fn discard_torn_tail<E: DurableAuditRecord>(
    path: &Path,
) -> Result<u64, DurableAuditError> {
    validate_target(path)?;
    let mut file = match open_existing(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(0),
        opened => opened.map_err(|error| io_failure("open", &error))?,
    };
    let metadata = file
        .metadata()
        .map_err(|error| io_failure("metadata", &error))?;
    if !metadata.is_file() {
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
    let kept = torn_from::<E>(&bytes)?;
    let discarded = (bytes.len() - kept) as u64;
    if discarded == 0 {
        return Ok(0);
    }
    file.set_len(kept as u64)
        .and_then(|()| file.sync_all())
        .map_err(|error| io_failure("truncate", &error))?;
    Ok(discarded)
}

/// Where the unfinished end of `bytes` starts, or their length without one.
///
/// Every complete part ends in a newline and holds no other, and a crash
/// leaves a beginning of the last append, zeros where the file system had
/// grown the file, or both. So the unfinished end is what follows the last
/// newline. Everything before it must be valid: a defect there is corruption,
/// not a crash, and is returned as the error that opening reports.
fn torn_from<E: DurableAuditRecord>(bytes: &[u8]) -> Result<usize, DurableAuditError> {
    match bytes.iter().rposition(|byte| *byte == b'\n') {
        Some(newline) => {
            let kept = newline + 1;
            decode_bytes::<E>(&bytes[..kept])?;
            Ok(kept)
        }
        // The crash interrupted the creation of the file.
        None => {
            let written = bytes.iter().rposition(|byte| *byte != 0);
            let header = &bytes[..written.map_or(0, |last| last + 1)];
            if E::MAGIC.starts_with(header) {
                Ok(0)
            } else {
                Err(corrupt(0, "unsupported or missing header"))
            }
        }
    }
}

fn open_existing(path: &Path) -> std::io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        // As in `open_audit_file`: never through a link swapped in meanwhile.
        options.custom_flags(libc::O_NOFOLLOW);
    }
    options.open(path)
}

#[cfg(test)]
#[path = "durable_audit_tail_tests.rs"]
mod tests;
