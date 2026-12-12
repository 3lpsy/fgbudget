/// Why the worker could not be built or a run could not start. Messages name settings and
/// rules, never their values.
#[derive(Debug, thiserror::Error)]
pub enum WorkerError {
    /// A setting or the file it names is unusable. The server stops at startup.
    #[error("{0}")]
    Setup(String),
    /// The bridge refused the configured setup token; it is not sent again.
    #[error("{0}")]
    Seed(String),
    #[error(transparent)]
    Bank(#[from] fgbudget_bank_sync_api::BankSyncError),
    #[error("budget file not found")]
    NotFound,
    #[error(transparent)]
    Query(#[from] fgbudget_queries::QueryError),
}

impl WorkerError {
    /// A setting that cannot be used, named with why.
    pub fn setup(setting: &str, error: impl std::fmt::Display) -> Self {
        Self::Setup(format!("{setting}: {error}"))
    }
}
