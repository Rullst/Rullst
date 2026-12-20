/// Stable minimized errors; never carries provider bodies, secrets or URLs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum MediaError {
    #[error("invalid media input")]
    InvalidInput,
    #[error("invalid media configuration")]
    Configuration,
    #[error("media permission denied")]
    Denied,
    #[error("media asset unavailable")]
    NotFound,
    #[error("media state or revision conflict")]
    Conflict,
    #[error("media operation already in progress")]
    Busy,
    #[error("media capacity exceeded")]
    Capacity,
    #[error("trusted media clock unavailable or moved backwards")]
    Clock,
    #[error("media capability expired")]
    Expired,
    #[error("media provider temporarily unavailable")]
    Unavailable,
    #[error("media provider rejected the request")]
    Rejected,
    #[error("media provider response violated its contract")]
    Protocol,
    #[error("media operation outcome uncertain; reconcile persisted state")]
    Uncertain,
    #[error("media storage unavailable")]
    Storage,
    /// `SqliteMedia::initialize` or `open` (v13): the file stayed locked by
    /// another connection, or its disk stalled, past every attempt's wait.
    /// Nothing was changed; try again later. Since 13.1 a failed
    /// `initialize` removes the file it created, so it can run again.
    #[error("media storage stayed locked or stalled while opening")]
    StorageTimeout,
    #[error("media signature invalid")]
    Signature,
    #[error("media capability unsupported")]
    Unsupported,
    /// `sqlite::MediaService::with_operation_timeout` (13.1): the operation
    /// timeout is outside 5 to 120 seconds. Nothing was configured.
    #[error("media operation timeout outside 5 to 120 seconds (with_operation_timeout)")]
    OperationTimeoutOutOfRange,
}
