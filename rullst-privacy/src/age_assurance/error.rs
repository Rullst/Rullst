/// Errors intentionally exclude provider payloads and subject identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum AgeError {
    #[error("invalid age-assurance configuration")]
    InvalidConfiguration,
    #[error("the method does not satisfy the configured risk policy")]
    MethodNotAllowed,
    #[error("invalid age-assurance challenge or clock")]
    InvalidChallenge,
    #[error("invalid, unsupported or unauthenticated age challenge token")]
    InvalidChallengeToken,
    #[error("age-assurance challenge expired")]
    Expired,
    #[error("age evidence does not match the current policy or authenticated context")]
    BindingMismatch,
    #[error("invalid or oversized age attestation")]
    InvalidAttestation,
    #[error("age attestation signature is invalid")]
    InvalidSignature,
    #[error("age evidence was already consumed")]
    Replay,
    #[error("shared durable replay protection is required in production")]
    DurableReplayRequired,
    #[error("replay protection is unavailable")]
    StoreUnavailable,
    /// `SqliteReplayStore::open` (v13): the file stayed locked by another
    /// connection, or its disk stalled, past every attempt's wait. Nothing
    /// was changed; try again later.
    #[error("replay protection storage stayed locked or stalled while opening")]
    StoreTimeout,
    #[error("replay protection capacity reached")]
    StoreCapacity,
    /// The store's [`SubjectLimit`](super::SubjectLimit) (13.1.0): this
    /// subject already holds as many unexpired claims as one may.
    #[error("this subject holds as many live age claims as one may")]
    SubjectCapacity,
    #[error("replay protection configuration or schema does not match")]
    StoreConfiguration,
    #[error("server clock moved backwards across age verification")]
    ClockRollback,
    #[error("offline age evidence cannot authorize production access")]
    MockInProduction,
    #[error("operating-system randomness is unavailable")]
    EntropyUnavailable,
}
