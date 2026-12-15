//! Room a durable audit file keeps for records that must follow (13.1).
//!
//! A tool call's `Authorized` record keeps room for its outcome record, so the
//! tool never runs when its outcome could not be recorded afterwards. Every
//! other append must leave the kept room free.

use super::{DurableAuditError, MAX_AI_AUDIT_RECORDS};

/// What an append does to the room kept for later records.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reservation {
    /// Neither keeps nor uses room.
    None,
    /// Keeps room for one later record no longer than this frame.
    Keep,
    /// Uses the room that one earlier `Keep` append kept.
    Use,
}

/// Records and bytes kept for later records. Process-local: reopening a file
/// starts with none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct KeptRoom {
    records: usize,
    bytes: u64,
}

impl KeptRoom {
    /// Checks that a file of `records` and `bytes` can take one frame of
    /// `frame_bytes` appended with `reservation`, and still hold the room kept
    /// afterwards, within `max_bytes` and the record ceiling.
    pub(super) fn check(
        self,
        records: usize,
        bytes: u64,
        max_bytes: u64,
        frame_bytes: u64,
        reservation: Reservation,
    ) -> Result<(), DurableAuditError> {
        let after = self.after(frame_bytes, reservation);
        let final_records = records.saturating_add(1).saturating_add(after.records);
        if final_records > MAX_AI_AUDIT_RECORDS {
            return Err(DurableAuditError::RecordCapacityExceeded);
        }
        let final_bytes = bytes
            .checked_add(frame_bytes)
            .and_then(|total| total.checked_add(after.bytes))
            .ok_or(DurableAuditError::CapacityExceeded)?;
        if final_bytes > max_bytes {
            return Err(DurableAuditError::CapacityExceeded);
        }
        Ok(())
    }

    /// The room kept after appending one frame of `frame_bytes`.
    pub(super) fn after(self, frame_bytes: u64, reservation: Reservation) -> Self {
        match reservation {
            Reservation::None => self,
            Reservation::Keep => Self {
                records: self.records.saturating_add(1),
                bytes: self.bytes.saturating_add(frame_bytes),
            },
            // An outcome may be shorter than the record that kept its room;
            // the difference is released once no room is kept.
            Reservation::Use => match self.records {
                0 | 1 => Self::default(),
                records => Self {
                    records: records - 1,
                    bytes: self.bytes.saturating_sub(frame_bytes),
                },
            },
        }
    }
}

#[cfg(test)]
#[path = "durable_audit_room_tests.rs"]
mod tests;
