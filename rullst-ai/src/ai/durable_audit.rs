//! Shared bounded file format for local AI audit evidence.

use serde::{Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};
use std::{
    fs::{File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    marker::PhantomData,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

#[path = "durable_audit_error.rs"]
mod error;
pub use error::{DurableAuditError, DurableAuditRepair, DurableAuditSnapshot};
#[path = "durable_audit_flush.rs"]
mod flush;
use flush::Flushed;
#[path = "durable_audit_room.rs"]
mod room;
use room::KeptRoom;
pub(crate) use room::Reservation;
#[path = "durable_audit_tail.rs"]
mod tail;
pub(crate) use tail::discard_torn_tail;

/// Maximum supported size for one durable local AI audit file (16 MiB).
pub const MAX_AI_AUDIT_BYTES: u64 = 16 * 1024 * 1024;
/// Maximum number of events retained in one durable local AI audit file.
pub const MAX_AI_AUDIT_RECORDS: usize = 4_096;

const MIN_AI_AUDIT_BYTES: u64 = 512;
const MAX_AI_AUDIT_RECORD_BYTES: usize = 16 * 1024;
const LENGTH_HEX_BYTES: usize = 8;
const DIGEST_HEX_BYTES: usize = 64;
const FRAME_PREFIX_BYTES: usize = LENGTH_HEX_BYTES + 1 + DIGEST_HEX_BYTES + 1;

pub(crate) trait DurableAuditRecord: Serialize + DeserializeOwned {
    const MAGIC: &'static [u8];

    fn validate(&self) -> Result<(), &'static str>;
}

struct AuditState {
    file: File,
    bytes: u64,
    records: usize,
    healthy: bool,
    kept: KeptRoom,
}

/// One audit file, shared by the clones of its [`DurableAuditLog`].
struct Shared {
    /// The file, its validated length and counters: held while a frame is
    /// checked and written, and while [`DurableAuditLog::entries`] re-reads.
    state: Mutex<AuditState>,
    /// The flush that confirms written frames; see `durable_audit_flush.rs`.
    /// Taken before `state` whenever both are held.
    flushed: Mutex<Flushed>,
    max_bytes: u64,
}

pub(crate) struct DurableAuditLog<E> {
    shared: Arc<Shared>,
    event: PhantomData<fn() -> E>,
}

impl<E> Clone for DurableAuditLog<E> {
    fn clone(&self) -> Self {
        Self {
            shared: Arc::clone(&self.shared),
            event: PhantomData,
        }
    }
}

impl<E> DurableAuditLog<E>
where
    E: DurableAuditRecord,
{
    pub(crate) fn try_open(path: impl Into<PathBuf>) -> Result<Self, DurableAuditError> {
        Self::try_open_with_max_bytes(path, MAX_AI_AUDIT_BYTES)
    }

    pub(crate) fn try_open_with_max_bytes(
        path: impl Into<PathBuf>,
        max_bytes: u64,
    ) -> Result<Self, DurableAuditError> {
        if !(MIN_AI_AUDIT_BYTES..=MAX_AI_AUDIT_BYTES).contains(&max_bytes) {
            return Err(DurableAuditError::InvalidCapacity);
        }
        let path = path.into();
        validate_target(&path)?;
        let mut file = open_audit_file(&path)?;
        // Before the first read, so a repair cannot shorten what is read.
        tail::share_with_trails(&file)?;
        let metadata = file
            .metadata()
            .map_err(|error| io_failure("metadata", &error))?;
        if !metadata.is_file() {
            return Err(DurableAuditError::UnsafeFileType);
        }
        if metadata.len() > max_bytes {
            return Err(DurableAuditError::CapacityExceeded);
        }

        let (bytes, records) = if metadata.len() == 0 {
            file.write_all(E::MAGIC)
                .map_err(|error| io_failure("initialize", &error))?;
            file.sync_data()
                .map_err(|error| io_failure("initialize sync", &error))?;
            (E::MAGIC.len() as u64, 0)
        } else {
            let (bytes, events) = decode_file::<E>(&mut file, max_bytes)?;
            (bytes, events.len())
        };

        let flushed = Flushed::new(&file, bytes)?;
        Ok(Self {
            shared: Arc::new(Shared {
                state: Mutex::new(AuditState {
                    file,
                    bytes,
                    records,
                    healthy: true,
                    kept: KeptRoom::default(),
                }),
                flushed: Mutex::new(flushed),
                max_bytes,
            }),
            event: PhantomData,
        })
    }

    pub(crate) fn append(&self, event: E) -> Result<(), DurableAuditError> {
        self.append_reserving(event, Reservation::None)
    }

    /// Appends `event` with `reservation` (see [`Reservation`]) and returns
    /// once a flush that began after its frame was written has succeeded.
    pub(crate) fn append_reserving(
        &self,
        event: E,
        reservation: Reservation,
    ) -> Result<(), DurableAuditError> {
        let end = self.write_frame(&event, reservation)?;
        self.flush_through(end)
    }

    /// Checks and writes the frame of `event`, and returns the file length
    /// after it. The frame is written but not yet flushed.
    fn write_frame(&self, event: &E, reservation: Reservation) -> Result<u64, DurableAuditError> {
        event
            .validate()
            .map_err(|reason| DurableAuditError::InvalidEvent { reason })?;
        let payload = serde_json::to_vec(event).map_err(|_| DurableAuditError::Encoding)?;
        let frame = encode_frame(&payload)?;
        let mut state = self
            .shared
            .state
            .lock()
            .map_err(|_| DurableAuditError::LockUnavailable)?;
        ensure_writer_state(&state, self.shared.max_bytes, frame.len(), reservation)?;

        let previous_bytes = state.bytes;
        #[cfg(windows)]
        position_at_end(&mut state.file, previous_bytes)?;
        if let Err(write_error) = state.file.write_all(&frame) {
            return Err(recover_partial_write(
                &mut state,
                previous_bytes,
                &write_error,
            ));
        }
        state.bytes = state
            .bytes
            .checked_add(frame.len() as u64)
            .ok_or(DurableAuditError::CapacityExceeded)?;
        state.records = state.records.saturating_add(1);
        state.kept = state.kept.after(frame.len() as u64, reservation);
        Ok(state.bytes)
    }

    /// Re-reads and validates the whole file while holding the lock that
    /// every append needs, so appends wait for it.
    pub(crate) fn entries(&self) -> Result<Vec<E>, DurableAuditError> {
        let mut state = self
            .shared
            .state
            .lock()
            .map_err(|_| DurableAuditError::LockUnavailable)?;
        if !state.healthy {
            return Err(DurableAuditError::UnhealthyWriter);
        }
        verify_unchanged(&state)?;
        let (bytes, events) = decode_file::<E>(&mut state.file, self.shared.max_bytes)?;
        state.bytes = bytes;
        state.records = events.len();
        Ok(events)
    }

    pub(crate) fn snapshot(&self) -> Result<DurableAuditSnapshot, DurableAuditError> {
        let state = self
            .shared
            .state
            .lock()
            .map_err(|_| DurableAuditError::LockUnavailable)?;
        if !state.healthy {
            return Err(DurableAuditError::UnhealthyWriter);
        }
        verify_unchanged(&state)?;
        Ok(DurableAuditSnapshot {
            records: state.records,
            bytes: state.bytes,
            max_bytes: self.shared.max_bytes,
        })
    }
}

fn open_audit_file(path: &Path) -> Result<File, DurableAuditError> {
    let mut options = OpenOptions::new();
    #[cfg(not(windows))]
    options.read(true).append(true).create(true);
    // A Windows append handle lacks the write-data access that `set_len`
    // needs, so a partial write could never be rolled back there. Open for
    // writing instead; `position_at_end` places every frame at the end.
    #[cfg(windows)]
    options.read(true).write(true).create(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;

        // Close the validate/open race: even if the path is exchanged after
        // `symlink_metadata`, the kernel must reject a final-component link.
        options.custom_flags(libc::O_NOFOLLOW);
    }
    options
        .open(path)
        .map_err(|error| tail::open_failure(&error))
}

/// Moves the Windows write handle to the end before a frame is written, where
/// O_APPEND puts it on Unix. Same single-writer assumption as on Unix: one
/// `DurableAuditLog` owns the file, its mutex serializes this seek with the
/// write, and growth by any other writer is `ExternalModification`.
#[cfg(windows)]
// Compiled only on Windows; the Linux mutation gate cannot run it.
#[cfg_attr(mutants, mutants::skip)]
fn position_at_end(file: &mut File, expected_bytes: u64) -> Result<(), DurableAuditError> {
    let end = file
        .seek(SeekFrom::End(0))
        .map_err(|error| io_failure("seek", &error))?;
    if end != expected_bytes {
        return Err(DurableAuditError::ExternalModification);
    }
    Ok(())
}

fn validate_target(path: &Path) -> Result<(), DurableAuditError> {
    if path.as_os_str().is_empty() {
        return Err(DurableAuditError::InvalidPath);
    }
    match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => {
            Err(DurableAuditError::UnsafeFileType)
        }
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(io_failure("metadata", &error)),
    }
}

fn ensure_writer_state(
    state: &AuditState,
    max_bytes: u64,
    frame_bytes: usize,
    reservation: Reservation,
) -> Result<(), DurableAuditError> {
    if !state.healthy {
        return Err(DurableAuditError::UnhealthyWriter);
    }
    verify_unchanged(state)?;
    state.kept.check(
        state.records,
        state.bytes,
        max_bytes,
        frame_bytes as u64,
        reservation,
    )
}

fn verify_unchanged(state: &AuditState) -> Result<(), DurableAuditError> {
    let length = state
        .file
        .metadata()
        .map_err(|error| io_failure("metadata", &error))?
        .len();
    if length != state.bytes {
        return Err(DurableAuditError::ExternalModification);
    }
    Ok(())
}

/// Truncates a partly written frame away and returns the append's error.
fn recover_partial_write(
    state: &mut AuditState,
    previous_bytes: u64,
    write_error: &io::Error,
) -> DurableAuditError {
    if state.file.set_len(previous_bytes).is_err() || state.file.sync_data().is_err() {
        state.healthy = false;
        return DurableAuditError::RecoveryFailed;
    }
    io_failure("append", write_error)
}

fn encode_frame(payload: &[u8]) -> Result<Vec<u8>, DurableAuditError> {
    if payload.len() > MAX_AI_AUDIT_RECORD_BYTES {
        return Err(DurableAuditError::RecordTooLarge);
    }
    let digest = sha256_hex(payload);
    let prefix = format!("{:08x}:{digest}:", payload.len());
    let capacity = prefix
        .len()
        .checked_add(payload.len())
        .and_then(|length| length.checked_add(1))
        .ok_or(DurableAuditError::RecordTooLarge)?;
    let mut frame = Vec::with_capacity(capacity);
    frame.extend_from_slice(prefix.as_bytes());
    frame.extend_from_slice(payload);
    frame.push(b'\n');
    Ok(frame)
}

fn decode_file<E>(file: &mut File, max_bytes: u64) -> Result<(u64, Vec<E>), DurableAuditError>
where
    E: DurableAuditRecord,
{
    let length = file
        .metadata()
        .map_err(|error| io_failure("metadata", &error))?
        .len();
    if length > max_bytes {
        return Err(DurableAuditError::CapacityExceeded);
    }
    file.seek(SeekFrom::Start(0))
        .map_err(|error| io_failure("seek", &error))?;
    let mut bytes = Vec::with_capacity(length as usize);
    file.take(max_bytes.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|error| io_failure("read", &error))?;
    file.seek(SeekFrom::End(0))
        .map_err(|error| io_failure("seek", &error))?;
    if bytes.len() as u64 != length {
        return Err(DurableAuditError::ExternalModification);
    }
    Ok((length, decode_bytes(&bytes)?))
}

fn decode_bytes<E>(bytes: &[u8]) -> Result<Vec<E>, DurableAuditError>
where
    E: DurableAuditRecord,
{
    if !bytes.starts_with(E::MAGIC) {
        return Err(corrupt(0, "unsupported or missing header"));
    }

    let mut cursor = E::MAGIC.len();
    let mut events = Vec::new();
    while cursor < bytes.len() {
        if events.len() >= MAX_AI_AUDIT_RECORDS {
            return Err(DurableAuditError::RecordCapacityExceeded);
        }
        let relative_end = bytes[cursor..]
            .iter()
            .position(|byte| *byte == b'\n')
            .ok_or_else(|| corrupt(events.len() + 1, "truncated frame"))?;
        // `end` indexes the newline inside `bytes`, so `end + 1` is at most
        // `bytes.len()` and neither sum can overflow.
        let end = cursor + relative_end;
        events.push(decode_frame::<E>(&bytes[cursor..end], events.len() + 1)?);
        cursor = end + 1;
    }
    Ok(events)
}

fn decode_frame<E>(frame: &[u8], record: usize) -> Result<E, DurableAuditError>
where
    E: DurableAuditRecord,
{
    if frame.len() < FRAME_PREFIX_BYTES
        || frame.get(LENGTH_HEX_BYTES) != Some(&b':')
        || frame.get(LENGTH_HEX_BYTES + 1 + DIGEST_HEX_BYTES) != Some(&b':')
    {
        return Err(corrupt(record, "invalid frame header"));
    }
    let length_text = std::str::from_utf8(&frame[..LENGTH_HEX_BYTES])
        .map_err(|_| corrupt(record, "invalid length"))?;
    let payload_length =
        usize::from_str_radix(length_text, 16).map_err(|_| corrupt(record, "invalid length"))?;
    if payload_length > MAX_AI_AUDIT_RECORD_BYTES {
        return Err(corrupt(record, "record length exceeds limit"));
    }
    let payload = &frame[FRAME_PREFIX_BYTES..];
    if payload.len() != payload_length {
        return Err(corrupt(record, "record length mismatch"));
    }
    let expected_digest = sha256_hex(payload);
    let recorded_digest = &frame[LENGTH_HEX_BYTES + 1..LENGTH_HEX_BYTES + 1 + DIGEST_HEX_BYTES];
    if expected_digest.as_bytes() != recorded_digest {
        return Err(corrupt(record, "digest mismatch"));
    }
    let event: E =
        serde_json::from_slice(payload).map_err(|_| corrupt(record, "invalid event JSON"))?;
    event.validate().map_err(|reason| corrupt(record, reason))?;
    Ok(event)
}

fn sha256_hex(payload: &[u8]) -> String {
    let digest = Sha256::digest(payload);
    let mut output = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(output, "{byte:02x}");
    }
    output
}

const fn corrupt(record: usize, reason: &'static str) -> DurableAuditError {
    DurableAuditError::CorruptRecord { record, reason }
}

fn io_failure(operation: &'static str, error: &io::Error) -> DurableAuditError {
    DurableAuditError::Io {
        operation,
        kind: error.kind(),
    }
}

#[cfg(test)]
#[path = "durable_audit_tests.rs"]
mod tests;
