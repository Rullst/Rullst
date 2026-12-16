//! Exact record and byte boundaries of the room kept for later records.
use super::*;

const fn kept(records: usize, bytes: u64) -> KeptRoom {
    KeptRoom { records, bytes }
}

const RECORDS: DurableAuditError = DurableAuditError::RecordCapacityExceeded;
const BYTES: DurableAuditError = DurableAuditError::CapacityExceeded;

#[test]
fn a_plain_append_needs_its_record_and_leaves_the_kept_room_free() {
    let none = KeptRoom::default();
    assert_eq!(none.check(4_095, 0, 1_000, 10, Reservation::None), Ok(()));
    assert_eq!(
        none.check(4_096, 0, 1_000, 10, Reservation::None),
        Err(RECORDS)
    );
    assert_eq!(none.check(0, 990, 1_000, 10, Reservation::None), Ok(()));
    assert_eq!(none.check(0, 991, 1_000, 10, Reservation::None), Err(BYTES));
    assert_eq!(
        none.check(0, u64::MAX, u64::MAX, 10, Reservation::None),
        Err(BYTES)
    );

    // One record and 100 bytes kept by an earlier authorization.
    let one = kept(1, 100);
    assert_eq!(one.check(4_094, 0, 1_000, 10, Reservation::None), Ok(()));
    assert_eq!(
        one.check(4_095, 0, 1_000, 10, Reservation::None),
        Err(RECORDS)
    );
    assert_eq!(one.check(0, 890, 1_000, 10, Reservation::None), Ok(()));
    assert_eq!(one.check(0, 891, 1_000, 10, Reservation::None), Err(BYTES));
    assert_eq!(one.after(10, Reservation::None), one);
}

#[test]
fn keeping_room_needs_two_records_and_twice_the_frame() {
    let none = KeptRoom::default();
    assert_eq!(none.check(4_094, 0, 1_000, 10, Reservation::Keep), Ok(()));
    assert_eq!(
        none.check(4_095, 0, 1_000, 10, Reservation::Keep),
        Err(RECORDS)
    );
    assert_eq!(none.check(0, 980, 1_000, 10, Reservation::Keep), Ok(()));
    assert_eq!(none.check(0, 981, 1_000, 10, Reservation::Keep), Err(BYTES));
    assert_eq!(none.after(10, Reservation::Keep), kept(1, 10));
    assert_eq!(kept(1, 10).after(20, Reservation::Keep), kept(2, 30));
    // A second authorization also leaves the first one's room free.
    assert_eq!(
        kept(1, 10).check(0, 970, 1_000, 10, Reservation::Keep),
        Ok(())
    );
    assert_eq!(
        kept(1, 10).check(0, 971, 1_000, 10, Reservation::Keep),
        Err(BYTES)
    );
}

#[test]
fn an_outcome_uses_the_room_its_authorization_kept() {
    let one = kept(1, 10);
    assert_eq!(one.check(4_095, 0, 1_000, 10, Reservation::Use), Ok(()));
    assert_eq!(
        one.check(4_096, 0, 1_000, 10, Reservation::Use),
        Err(RECORDS)
    );
    assert_eq!(one.check(0, 990, 1_000, 10, Reservation::Use), Ok(()));
    assert_eq!(one.check(0, 991, 1_000, 10, Reservation::Use), Err(BYTES));
    // A shorter outcome releases the whole room once none is kept.
    assert_eq!(one.after(9, Reservation::Use), KeptRoom::default());
    assert_eq!(kept(2, 30).after(10, Reservation::Use), kept(1, 20));
    // With two kept, one outcome leaves the other's room.
    assert_eq!(
        kept(2, 30).check(0, 970, 1_000, 10, Reservation::Use),
        Ok(())
    );
    assert_eq!(
        kept(2, 30).check(0, 971, 1_000, 10, Reservation::Use),
        Err(BYTES)
    );
    // Without kept room an outcome is a plain append.
    let none = KeptRoom::default();
    assert_eq!(none.after(10, Reservation::Use), none);
    assert_eq!(none.check(4_095, 0, 1_000, 10, Reservation::Use), Ok(()));
}
