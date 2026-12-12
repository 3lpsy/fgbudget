use fgbudget_queries::QueryError;

/// Why a sign-in step could not be carried out. Nothing here is the user's fault.
#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    #[error("the system has no randomness to give")]
    Random,
    #[error(transparent)]
    Query(#[from] QueryError),
}
