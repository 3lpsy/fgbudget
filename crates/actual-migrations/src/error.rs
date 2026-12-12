use sea_orm::DbErr;
use thiserror::Error;

use crate::set::MigrationSetError;

/// Why a budget database could not be brought up to date.
#[derive(Debug, Error)]
pub enum MigrateError {
    #[error("budget database: {0}")]
    Db(#[from] DbErr),
    #[error(transparent)]
    Set(#[from] MigrationSetError),
    /// A row from before the migration holds a value the client's own code fails on.
    #[error("migration {migration}: {detail}")]
    Legacy {
        migration: i64,
        detail: &'static str,
    },
}
