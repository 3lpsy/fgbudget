use fgbudget_queries::QueryError;

#[derive(Debug, thiserror::Error)]
pub enum ProposalError {
    /// The budget already holds as many pending proposals as the settings allow.
    #[error("this budget already has {0} proposals waiting")]
    TooMany(u32),
    #[error(transparent)]
    Query(#[from] QueryError),
}
