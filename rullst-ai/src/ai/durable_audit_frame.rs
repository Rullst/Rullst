//! The bounded frame format of a durable audit file: a version header, then
//! one `length:sha256:json` line per record.

use super::{
    DIGEST_HEX_BYTES, DurableAuditError, DurableAuditRecord, FRAME_PREFIX_BYTES, LENGTH_HEX_BYTES,
    MAX_AI_AUDIT_RECORD_BYTES, MAX_AI_AUDIT_RECORDS, io_failure,
};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
};

pub(super) fn encode_frame(payload: &[u8]) -> Result<Vec<u8>, DurableAuditError> {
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

pub(super) fn decode_file<E>(
    file: &mut File,
    max_bytes: u64,
) -> Result<(u64, Vec<E>), DurableAuditError>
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
    Ok((length, events))
}

pub(super) fn decode_frame<E>(frame: &[u8], record: usize) -> Result<E, DurableAuditError>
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

pub(super) fn sha256_hex(payload: &[u8]) -> String {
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
