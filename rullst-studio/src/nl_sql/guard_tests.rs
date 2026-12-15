#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::approval::ApprovalSigner;
use super::guard::{MAX_NL_SQL_BYTES, validate_read_only_sql};

#[test]
fn line_endings_are_canonical_before_the_length_check_and_the_signature() {
    assert_eq!(
        validate_read_only_sql("SELECT 1\r\nAS n").as_deref(),
        Ok("SELECT 1\nAS n")
    );
    assert_eq!(
        validate_read_only_sql("SELECT 1\rAS n\r\n").as_deref(),
        Ok("SELECT 1\nAS n")
    );
    assert_eq!(
        validate_read_only_sql("SELECT 'a\r\nb'\n,\r2").as_deref(),
        Ok("SELECT 'a\nb'\n,\n2")
    );

    // The token is made for the text the page shows (LF) and checked against
    // the text a browser posts back (CRLF).
    let signer = ApprovalSigner::from_key([0x5a_u8; 32]);
    let token = signer
        .sign(&validate_read_only_sql("SELECT 1\nAS n").unwrap())
        .unwrap();
    assert!(signer.verify(&validate_read_only_sql("SELECT 1\r\nAS n").unwrap(), &token));
    assert!(!signer.verify(&validate_read_only_sql("SELECT 1 AS n").unwrap(), &token));

    // A statement at the byte limit stays within it when posted with CRLF.
    let lf = format!("SELECT 1\nAS {}", "n".repeat(MAX_NL_SQL_BYTES - 12));
    assert_eq!(lf.len(), 4096);
    let crlf = lf.replace('\n', "\r\n");
    assert_eq!(crlf.len(), 4097);
    assert_eq!(validate_read_only_sql(&crlf).as_deref(), Ok(lf.as_str()));
}
