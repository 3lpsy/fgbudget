use fgbudget_actual_migrations::{MigrateError, MigrationSetError};
use sea_orm::DbErr;
use thiserror::Error;

/// Why a budget file operation failed.
#[derive(Debug, Error)]
pub enum BudgetFileError {
    #[error("budget file: {0}")]
    Io(#[from] std::io::Error),
    #[error("budget database: {0}")]
    Db(#[from] DbErr),
    #[error(transparent)]
    Migrate(#[from] MigrateError),
    #[error(transparent)]
    Unpack(#[from] UnpackError),
    #[error("a budget database already exists in this directory")]
    AlreadyExists,
    #[error("metadata.json is not a metadata object with an id")]
    InvalidMetadata,
    #[error("messages_clock does not hold a timestamp and a merkle trie")]
    InvalidClock,
    #[error("the zip could not be written: {0}")]
    Zip(String),
}

/// Why an uploaded zip was refused. Each is the uploader's fault, never the server's.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum UnpackError {
    #[error("the archive, an entry or the total is over the size limit")]
    TooLarge,
    #[error("not a zip archive")]
    NotZip,
    #[error("an entry name leaves the archive root")]
    UnsafeEntryName,
    #[error("an entry other than db.sqlite and metadata.json")]
    UnexpectedEntry,
    #[error("an entry appears twice")]
    DuplicateEntry,
    #[error("{0} is missing")]
    MissingEntry(&'static str),
    #[error("metadata.json is not a metadata object with an id")]
    InvalidMetadata,
    #[error("the file is end-to-end encrypted")]
    Encrypted,
    #[error("db.sqlite is not a SQLite database")]
    NotSqlite,
    #[error("db.sqlite is in write-ahead-log mode")]
    WalJournal,
    #[error("db.sqlite is damaged")]
    CorruptDatabase,
    #[error("db.sqlite is not a budget database")]
    NotBudget,
    #[error(transparent)]
    Migrations(#[from] MigrationSetError),
}
