use sea_orm::sqlx;

/// Why the store could not be opened, read or written.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("the log store's directory could not be created: {0}")]
    Directory(#[from] std::io::Error),
    #[error("the log store failed: {0}")]
    Database(#[from] sqlx::Error),
}
