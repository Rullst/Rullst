use super::{AgeError, SubjectBinding, SubjectLimit};
use std::{collections::BTreeMap, future::Future, sync::Mutex};

/// The host must substantiate a shared store's durability and atomicity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ReplayDurability {
    ProcessLocal,
    SharedDurable,
}

/// Store implementations are trusted server integrations. Atomically insert a
/// nonce until `expires_at`; return false if already claimed. Claims must survive
/// restart and be shared across every production verifier/replica. Never evict
/// unexpired entries to make space. Uncertain commits must fail closed.
/// Timestamps are trusted server Unix seconds; positive remaining lifetime is
/// bounded to 900 seconds. Reject clock rollback before pruning expired claims,
/// and a time past the year 9999 (a clock in milliseconds) before storing it.
/// Cancellation may leave a consumed nonce, but must never return permission.
///
/// Age evidence consumption and an application domain mutation are not one
/// transaction. The caller still owns domain idempotency and recovery.
pub trait ReplayStore: Send + Sync {
    fn durability(&self) -> ReplayDurability;

    fn claim(
        &self,
        nonce: [u8; 32],
        expires_at: i64,
        now: i64,
    ) -> impl Future<Output = Result<bool, AgeError>> + Send;

    /// [`claim`](Self::claim) for the subject of `binding`; the gate and the
    /// verifiers call this one (13.1.0). The default ignores the subject. A
    /// store with a bound per subject refuses with
    /// [`AgeError::SubjectCapacity`], counting only unexpired claims and
    /// inserting nothing. A wrapper must forward both methods, or the bound of
    /// the store it wraps is lost.
    fn claim_for(
        &self,
        binding: &SubjectBinding,
        nonce: [u8; 32],
        expires_at: i64,
        now: i64,
    ) -> impl Future<Output = Result<bool, AgeError>> + Send {
        let _ = binding;
        self.claim(nonce, expires_at, now)
    }
}

/// The last second of the year 9999, as in `rullst-supervision`. A clock that
/// reports milliseconds is past it: accepted once, such a time would become
/// the store's high-water mark and refuse every correct one after it.
pub(super) const MAX_TIME: i64 = 253_402_300_799;

pub(super) fn validate_claim(expires_at: i64, now: i64) -> Result<(), AgeError> {
    if !(0..=MAX_TIME).contains(&now) || expires_at <= now || expires_at - now > 900 {
        return Err(AgeError::InvalidChallenge);
    }
    Ok(())
}

#[cfg(any(feature = "sqlite", feature = "postgres"))]
pub(super) fn nonce_digest(nonce: &[u8; 32]) -> ring::digest::Digest {
    let mut hash = ring::digest::Context::new(&ring::digest::SHA256);
    hash.update(b"rullst.age-replay.v1\0");
    hash.update(nonce);
    hash.finish()
}

#[derive(Default)]
struct MemoryState {
    /// Expiry and, under a subject limit, the subject's digest by nonce.
    claims: BTreeMap<[u8; 32], (i64, Option<[u8; 32]>)>,
    last_now: i64,
}

/// Bounded offline/development store. Production verifier construction rejects it.
pub struct MemoryReplayStore {
    capacity: usize,
    subject_limit: Option<SubjectLimit>,
    state: Mutex<MemoryState>,
}

impl MemoryReplayStore {
    pub fn new(capacity: usize) -> Result<Self, AgeError> {
        if !(1..=100_000).contains(&capacity) {
            return Err(AgeError::InvalidConfiguration);
        }
        Ok(Self {
            capacity,
            subject_limit: None,
            state: Mutex::new(MemoryState::default()),
        })
    }

    /// Bounds the unexpired claims of each subject (13.1.0).
    pub fn with_subject_limit(mut self, limit: SubjectLimit) -> Self {
        self.subject_limit = Some(limit);
        self
    }

    fn claim_as(
        &self,
        subject: Option<[u8; 32]>,
        nonce: [u8; 32],
        expires_at: i64,
        now: i64,
    ) -> Result<bool, AgeError> {
        validate_claim(expires_at, now)?;
        let mut state = self.state.lock().map_err(|_| AgeError::StoreUnavailable)?;
        if now < state.last_now {
            return Err(AgeError::ClockRollback);
        }
        state.last_now = now;
        let claims = &mut state.claims;
        claims.retain(|_, (expiry, _)| *expiry > now);
        if claims.contains_key(&nonce) {
            return Ok(false);
        }
        if let (Some(limit), Some(subject)) = (&self.subject_limit, subject) {
            let live = claims
                .values()
                .filter(|(_, owner)| *owner == Some(subject))
                .count();
            if !limit.admits(live) {
                return Err(AgeError::SubjectCapacity);
            }
        }
        if claims.len() >= self.capacity {
            return Err(AgeError::StoreCapacity);
        }
        claims.insert(nonce, (expires_at, subject));
        Ok(true)
    }
}

impl ReplayStore for MemoryReplayStore {
    fn durability(&self) -> ReplayDurability {
        ReplayDurability::ProcessLocal
    }

    async fn claim(&self, nonce: [u8; 32], expires_at: i64, now: i64) -> Result<bool, AgeError> {
        self.claim_as(None, nonce, expires_at, now)
    }

    async fn claim_for(
        &self,
        binding: &SubjectBinding,
        nonce: [u8; 32],
        expires_at: i64,
        now: i64,
    ) -> Result<bool, AgeError> {
        let subject = self
            .subject_limit
            .as_ref()
            .map(|limit| limit.digest(binding));
        self.claim_as(subject, nonce, expires_at, now)
    }
}

impl<T: ReplayStore> ReplayStore for std::sync::Arc<T> {
    fn durability(&self) -> ReplayDurability {
        (**self).durability()
    }

    async fn claim(&self, nonce: [u8; 32], expires_at: i64, now: i64) -> Result<bool, AgeError> {
        (**self).claim(nonce, expires_at, now).await
    }

    async fn claim_for(
        &self,
        binding: &SubjectBinding,
        nonce: [u8; 32],
        expires_at: i64,
        now: i64,
    ) -> Result<bool, AgeError> {
        (**self).claim_for(binding, nonce, expires_at, now).await
    }
}
