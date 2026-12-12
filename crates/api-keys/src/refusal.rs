use fgbudget_queries::QueryError;

/// Why a presented key signs nobody in.
#[derive(Debug, thiserror::Error)]
pub enum KeyRefusal {
    /// No such key, or its user is disabled: the two look the same to a client.
    #[error("no such key")]
    Unknown,
    #[error("the key was revoked")]
    Revoked,
    #[error("too many failed attempts from this address")]
    TooManyFailures,
    #[error(transparent)]
    Query(#[from] QueryError),
}
