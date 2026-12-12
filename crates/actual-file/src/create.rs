use std::path::Path;

use fgbudget_actual_migrations::{create_default_database, migrate};
use sea_orm::DatabaseConnection;

use crate::connect::{OpenMode, create_new, open};
use crate::error::BudgetFileError;
use crate::layout::DB_FILE;
use crate::metadata::Metadata;
use crate::views::ensure_views;

/// Creates a new, empty budget in `dir` as a client would: upstream's default database, every
/// migration, the views and their hash, and `metadata.json`. Returns the database, open for
/// writing.
pub async fn create(
    dir: &Path,
    metadata: &Metadata,
) -> Result<DatabaseConnection, BudgetFileError> {
    if metadata.id.is_empty() {
        return Err(BudgetFileError::InvalidMetadata);
    }
    tokio::fs::create_dir_all(dir).await?;
    let path = dir.join(DB_FILE);
    if tokio::fs::try_exists(&path).await? {
        return Err(BudgetFileError::AlreadyExists);
    }
    let db = create_new(&path).await?;
    create_default_database(&db).await?;
    migrate(&db, Some(&metadata.to_value()?)).await?;
    ensure_views(&db).await?;
    db.close().await?;
    tokio::fs::File::open(&path).await?.sync_all().await?;
    metadata.write(dir).await?;
    Ok(open(&path, OpenMode::ReadWrite).await?)
}
