use sea_orm::DbErr;

/// Why a reference record could not be read or written. Nothing of a document is repeated.
#[derive(Debug, thiserror::Error)]
pub enum ReferenceError {
    #[error(transparent)]
    Db(#[from] DbErr),
    #[error(transparent)]
    Budget(#[from] fgbudget_actual_queries::QueryError),
    #[error(transparent)]
    Registry(#[from] fgbudget_open_budgets::RegistryError),
    #[error("budget not found")]
    FileNotFound,
    #[error(transparent)]
    Query(#[from] fgbudget_queries::QueryError),
    #[error("{0}")]
    Invalid(&'static str),
    #[error("the text is over {0} characters")]
    TooLong(usize),
    #[error("a budget keeps at most {0} reference documents")]
    TooMany(u32),
    /// A stored value this server could not have written.
    #[error("a stored reference record is malformed: {0}")]
    Stored(&'static str),
}

impl From<fgbudget_writes::FileError> for ReferenceError {
    fn from(error: fgbudget_writes::FileError) -> Self {
        match error {
            fgbudget_writes::FileError::NotFound => Self::FileNotFound,
            fgbudget_writes::FileError::Query(error) => Self::Query(error),
        }
    }
}
