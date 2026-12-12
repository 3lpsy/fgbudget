use std::path::PathBuf;

use fgbudget_open_budgets::RegistryError;
use fgbudget_queries::QueryError;
use sea_orm::DbErr;
use thiserror::Error;

/// Why no snapshot was written. A failed snapshot leaves nothing under its final name.
#[derive(Debug, Error)]
pub enum BackupError {
    #[error("{0} has no server.db: it is not a data directory")]
    NotADataDir(PathBuf),
    /// Inside `budgets/` a snapshot would look like a budget; inside the data directory
    /// itself it would mix with the data. `<data_dir>/backups` is the one place inside.
    #[error("a snapshot may not be written into the data directory itself or its budgets/")]
    InsideData,
    #[error("a snapshot named {0} already exists")]
    Exists(String),
    /// Budgets were uploaded or removed during every attempt.
    #[error("the budgets kept changing while they were copied")]
    Changing,
    #[error("budget {file_id} could not be packed")]
    Pack {
        file_id: String,
        #[source]
        source: RegistryError,
    },
    #[error(transparent)]
    Query(#[from] QueryError),
    #[error("database: {0}")]
    Db(#[from] DbErr),
    #[error("{what}")]
    Io {
        what: &'static str,
        #[source]
        source: std::io::Error,
    },
}

impl BackupError {
    pub(crate) fn io(what: &'static str) -> impl FnOnce(std::io::Error) -> Self {
        move |source| Self::Io { what, source }
    }
}
