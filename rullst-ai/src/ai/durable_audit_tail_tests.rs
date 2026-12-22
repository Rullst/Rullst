//! An unfinished append is removed on request; any other defect is refused.
use super::*;
use crate::ai::durable_audit::DurableAuditLog;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Note(String);

impl DurableAuditRecord for Note {
    const MAGIC: &'static [u8] = b"TEST-TAIL-V1\n";

    fn validate(&self) -> Result<(), &'static str> {
        Ok(())
    }
}

fn note(text: &str) -> Note {
    Note(text.to_string())
}

/// A fresh path under the temporary directory; the caller removes it.
fn scratch() -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let next = NEXT.fetch_add(1, Ordering::Relaxed);
    let name = format!("rullst-ai-durable-tail-{}-{next}", std::process::id());
    std::env::temp_dir().join(name)
}

/// The bytes of a trail holding `texts`.
fn file_with(texts: &[&str]) -> Vec<u8> {
    let path = scratch();
    let log = DurableAuditLog::<Note>::try_open(&path).expect("open");
    for text in texts {
        log.append(note(text)).expect("append");
    }
    drop(log);
    let bytes = std::fs::read(&path).expect("read");
    std::fs::remove_file(&path).expect("remove");
    bytes
}

#[test]
fn a_trail_opens_again_after_a_crash_cut_its_last_append_short() {
    let one = file_with(&["first"]);
    let two = file_with(&["first", "second"]);
    let mut torn: Vec<Vec<u8>> = (one.len() + 1..two.len())
        .map(|length| two[..length].to_vec())
        .collect();
    let mut zeros = one.clone();
    zeros.resize(one.len() + 100, 0);
    let mut both = two[..two.len() - 5].to_vec();
    both.resize(two.len() + 7, 0);
    torn.extend([zeros, both]);

    for bytes in torn {
        let path = scratch();
        std::fs::write(&path, &bytes).expect("write");
        assert!(matches!(
            DurableAuditLog::<Note>::try_open(&path),
            Err(DurableAuditError::CorruptRecord { record: 2, .. })
        ));
        let discarded = (bytes.len() - one.len()) as u64;
        assert_eq!(discard_torn_tail::<Note>(&path), Ok(discarded));
        assert_eq!(discard_torn_tail::<Note>(&path), Ok(0));
        let log = DurableAuditLog::<Note>::try_open(&path).expect("reopen");
        log.append(note("third")).expect("append");
        assert_eq!(
            log.entries().expect("entries"),
            [note("first"), note("third")]
        );
        drop(log);
        std::fs::remove_file(&path).expect("remove");
    }
}

#[test]
fn a_file_whose_creation_was_interrupted_starts_empty() {
    for bytes in [&b"TEST-"[..], b"TEST-TAIL-V1", b"TES\0\0\0", b"\0\0"] {
        let path = scratch();
        std::fs::write(&path, bytes).expect("write");
        assert!(DurableAuditLog::<Note>::try_open(&path).is_err());
        assert_eq!(
            discard_torn_tail::<Note>(&path),
            Ok(bytes.len() as u64),
            "{bytes:?}"
        );
        assert!(DurableAuditLog::<Note>::try_open(&path).is_ok());
        std::fs::remove_file(&path).expect("remove");
    }
    // Neither a missing nor an empty file has a tail.
    let path = scratch();
    assert_eq!(discard_torn_tail::<Note>(&path), Ok(0));
    assert!(!path.exists());
    std::fs::write(&path, b"").expect("write");
    assert_eq!(discard_torn_tail::<Note>(&path), Ok(0));
    std::fs::remove_file(&path).expect("remove");
}

#[test]
fn any_other_defect_is_refused_and_the_file_is_left_alone() {
    let mut damaged = file_with(&["first", "second"]);
    let at = Note::MAGIC.len() + 76;
    damaged[at] ^= 1;
    damaged.extend(b"0000");
    let mut hole = file_with(&["first"]);
    let end = hole.len();
    hole.resize(end + 40, 0);
    hole.extend(&file_with(&["first", "second"])[end..]);
    let foreign = b"notes that are not an audit trail".to_vec();
    let nearly = b"TESX\0\0".to_vec();
    let foreign_line = b"another format\nmore".to_vec();

    for (bytes, record) in [
        (damaged, 1),
        (hole, 2),
        (foreign, 0),
        (nearly, 0),
        (foreign_line, 0),
    ] {
        let path = scratch();
        std::fs::write(&path, &bytes).expect("write");
        assert!(
            matches!(
                discard_torn_tail::<Note>(&path),
                Err(DurableAuditError::CorruptRecord { record: found, .. }) if found == record
            ),
            "record {record}"
        );
        assert_eq!(std::fs::read(&path).expect("read"), bytes);
        std::fs::remove_file(&path).expect("remove");
    }
    assert_eq!(
        discard_torn_tail::<Note>(&std::env::temp_dir()),
        Err(DurableAuditError::UnsafeFileType)
    );
}

/// A file that exists but cannot be opened is an error, not a missing file.
#[test]
fn a_read_only_file_is_reported() {
    let path = scratch();
    std::fs::write(&path, b"TEST-").expect("write");
    let original = std::fs::metadata(&path).expect("metadata").permissions();
    let mut read_only = original.clone();
    read_only.set_readonly(true);
    std::fs::set_permissions(&path, read_only).expect("read-only");
    assert_eq!(
        discard_torn_tail::<Note>(&path),
        Err(DurableAuditError::Io {
            operation: "open",
            kind: ErrorKind::PermissionDenied,
        })
    );
    std::fs::set_permissions(&path, original).expect("writable");
    std::fs::remove_file(&path).expect("remove");
}

#[test]
fn a_file_over_the_ceiling_is_refused() {
    let path = scratch();
    let file = File::create(&path).expect("create");
    file.set_len(MAX_AI_AUDIT_BYTES + 1).expect("grow");
    assert_eq!(
        discard_torn_tail::<Note>(&path),
        Err(DurableAuditError::CapacityExceeded)
    );
    // At the ceiling the zeros are an interrupted creation.
    file.set_len(MAX_AI_AUDIT_BYTES).expect("shrink");
    assert_eq!(discard_torn_tail::<Note>(&path), Ok(MAX_AI_AUDIT_BYTES));
    std::fs::remove_file(&path).expect("remove");
}
