//! Revocation quota policy shared by the bundled JWT revocation stores.
//!
//! One global `max_entries` quota covers token (`jti`) rows and subject rows.
//! Token rows may use at most three quarters of it, and one subject at most
//! [`MAX_TOKEN_REVOCATIONS_PER_SUBJECT`] active token rows. When a new token
//! row would exceed either bound, or the store is full, `revoke_token` widens
//! instead: it records a subject cutoff that rejects every token of that
//! subject issued no later than the revoked token. The token is still revoked
//! (more broadly, which is safe), and one subject cannot exhaust the quota for
//! everyone else. The remaining quarter stays available for subject rows.

/// The issue-time cutoffs below which a subject row that is only a cutoff
/// (session version at most 1) can no longer reject a live token, at `now`:
/// such a row rejects tokens issued at or before its cutoff, and
/// `ApplicationJwtPolicy` refuses any token whose lifetime exceeds
/// `MAX_TOKEN_TTL` or whose expiry has passed, so every token it could reject
/// expired by `cutoff + MAX_TOKEN_TTL`. `MAX_CLOCK_SKEW` more covers processes
/// whose clocks trail this one. Zero (prune nothing) until that much time has
/// passed since the epoch.
pub(super) const fn expired_cutoff_bound(now: u64) -> u64 {
    now.saturating_sub(super::MAX_TOKEN_TTL.as_secs() + super::MAX_CLOCK_SKEW.as_secs())
}

/// Whether a subject row with this minimum session version and issue-time
/// cutoff (zero for none) can be dropped at `now` without accepting any
/// token it rejects: a version of at most 1 rejects nothing, because
/// `ApplicationJwtPolicy` refuses session version 0, so the row matters only
/// through a cutoff that a live token may still be issued before. The stores
/// call it with their own clock when they write, never with the `now` that a
/// caller passes to `is_revoked`.
pub(super) const fn subject_row_expired(
    minimum_session_version: u64,
    revoked_through_iat: u64,
    now: u64,
) -> bool {
    minimum_session_version <= 1
        && (revoked_through_iat == 0 || revoked_through_iat < expired_cutoff_bound(now))
}

/// Active token revocations one subject may hold before revocation widens.
pub(super) const MAX_TOKEN_REVOCATIONS_PER_SUBJECT: usize = 64;

/// Token rows allowed for a quota; the rest is reserved for subject rows.
pub(super) const fn token_revocation_limit(max_entries: usize) -> usize {
    max_entries - max_entries.div_ceil(4)
}

/// Whether a new token row must widen to a subject cutoff instead.
pub(super) const fn must_widen(
    subject_tokens: usize,
    tokens: usize,
    subjects: usize,
    max_entries: usize,
) -> bool {
    subject_tokens >= MAX_TOKEN_REVOCATIONS_PER_SUBJECT
        || tokens >= token_revocation_limit(max_entries)
        || tokens.saturating_add(subjects) >= max_entries
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_cutoffs_older_than_any_live_token_expire() {
        let margin = 30 * 24 * 60 * 60 + 5 * 60;
        assert_eq!(expired_cutoff_bound(margin + 100), 100);
        assert_eq!(expired_cutoff_bound(margin), 0);
        assert_eq!(expired_cutoff_bound(10), 0);
        let now = margin + 1_000;
        // Strictly before the bound: issued then, expired by now.
        assert!(subject_row_expired(1, 999, now));
        assert!(subject_row_expired(0, 1, now));
        assert!(!subject_row_expired(1, 1_000, now));
        assert!(!subject_row_expired(1, 1_001, now));
        // A version-1 row without a cutoff rejects nothing; a session-version
        // revocation is kept.
        assert!(subject_row_expired(1, 0, now));
        assert!(subject_row_expired(1, 0, 0));
        assert!(!subject_row_expired(2, 0, now));
        assert!(!subject_row_expired(2, 999, now));
        assert!(!subject_row_expired(1, 999, margin));
        assert!(!subject_row_expired(1, 1, margin));
    }

    #[test]
    fn token_rows_leave_a_subject_reserve() {
        assert_eq!(token_revocation_limit(1), 0);
        assert_eq!(token_revocation_limit(4), 3);
        assert_eq!(token_revocation_limit(16), 12);
        assert_eq!(token_revocation_limit(1_000_000), 750_000);
        assert!(!must_widen(0, 0, 0, 16));
        assert!(must_widen(MAX_TOKEN_REVOCATIONS_PER_SUBJECT, 0, 0, 1_000));
        assert!(must_widen(0, 12, 0, 16));
        assert!(must_widen(0, 2, 14, 16));
        assert!(!must_widen(
            MAX_TOKEN_REVOCATIONS_PER_SUBJECT - 1,
            11,
            4,
            16
        ));
    }
}
