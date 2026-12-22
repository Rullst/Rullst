//! How many live claims one subject may hold in a replay store.

use super::{AgeError, SubjectBinding};
use std::fmt;

/// An opt-in bound on the unexpired claims of one subject (13.1.0).
///
/// A replay store has one capacity for everyone, so a subject whose challenges
/// are assessed without a limit can fill it. With this bound its next claim
/// fails with [`AgeError::SubjectCapacity`] and other subjects are unaffected.
///
/// The subject is the `subject` and `tenant` of the [`SubjectBinding`]; its
/// session, audience and action do not count, so a new session has no new
/// allowance. A store keeps an HMAC-SHA256 of the two, never the values: the
/// `key` is a server secret, kept out of the store's database, because a user
/// id could be guessed from a plain digest. Every handle that claims from a
/// store needs the same limit and key: a claim made without a limit or under
/// another key is not counted. After a key change the claims made before it, which live
/// at most 15 minutes, no longer count.
#[derive(Clone)]
pub struct SubjectLimit {
    max_claims: usize,
    key: ring::hmac::Key,
}

impl fmt::Debug for SubjectLimit {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SubjectLimit")
            .field("max_claims", &self.max_claims)
            .finish_non_exhaustive()
    }
}

impl SubjectLimit {
    /// `max_claims` is 1..=100,000 and `key` 32 random bytes.
    pub fn new(max_claims: usize, key: [u8; 32]) -> Result<Self, AgeError> {
        if !(1..=100_000).contains(&max_claims) {
            return Err(AgeError::InvalidConfiguration);
        }
        Ok(Self {
            max_claims,
            key: ring::hmac::Key::new(ring::hmac::HMAC_SHA256, &key),
        })
    }

    /// Whether a subject with `live` unexpired claims may add another.
    pub(super) fn admits(&self, live: usize) -> bool {
        live < self.max_claims
    }

    pub(super) fn digest(&self, binding: &SubjectBinding) -> [u8; 32] {
        let mut context = ring::hmac::Context::with_key(&self.key);
        context.update(b"rullst.age-replay.subject.v1\0");
        // Neither value can contain NUL: a binding admits token characters.
        context.update(binding.tenant().as_bytes());
        context.update(b"\0");
        context.update(binding.subject().as_bytes());
        let mut digest = [0; 32];
        digest.copy_from_slice(context.sign().as_ref());
        digest
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn binding(subject: &str, tenant: &str, session: &str) -> SubjectBinding {
        SubjectBinding::new(subject, tenant, session, "app", "action").unwrap()
    }

    #[test]
    fn the_digest_depends_on_the_subject_the_tenant_and_the_key() {
        let limit = SubjectLimit::new(1, [1; 32]).unwrap();
        let digest = limit.digest(&binding("user", "school", "session-1"));
        assert_eq!(
            digest,
            limit.digest(&binding("user", "school", "session-2"))
        );
        for other in [("users", "chool"), ("school", "user"), ("user", "other")] {
            assert_ne!(
                digest,
                limit.digest(&binding(other.0, other.1, "session-1"))
            );
        }
        let other_key = SubjectLimit::new(1, [2; 32]).unwrap();
        assert_ne!(
            digest,
            other_key.digest(&binding("user", "school", "session-1"))
        );
    }

    #[test]
    fn the_limit_is_validated_and_debug_hides_the_key() {
        for invalid in [0, 100_001] {
            assert_eq!(
                SubjectLimit::new(invalid, [1; 32]).err(),
                Some(AgeError::InvalidConfiguration)
            );
        }
        let limit = SubjectLimit::new(100_000, [1; 32]).unwrap();
        assert!(limit.admits(99_999) && !limit.admits(100_000));
        assert_eq!(
            format!("{limit:?}"),
            "SubjectLimit { max_claims: 100000, .. }"
        );
    }
}
