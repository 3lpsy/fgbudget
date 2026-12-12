use std::path::Path;

use fgbudget_actual_migrations::{MigrationSet, applied_migrations, classify};
use sea_orm::{ConnectionTrait, DatabaseConnection, DbBackend, Statement};

use crate::archive::{Archive, Limits};
use crate::connect::{OpenMode, open};
use crate::error::{BudgetFileError, UnpackError};
use crate::layout::{DB_FILE, METADATA_FILE};
use crate::metadata::Metadata;

/// What an accepted upload holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Unpacked {
    pub metadata: Metadata,
    /// How the file's migrations relate to the mirrored release: current, behind or newer.
    pub migrations: MigrationSet,
}

/// Validates an uploaded zip and writes its `db.sqlite` and `metadata.json` into `dir`. On a
/// refusal neither file is left behind. `dir` must exist and hold no budget.
pub async fn unpack(zip: &[u8], limits: &Limits, dir: &Path) -> Result<Unpacked, BudgetFileError> {
    if zip.len() as u64 > limits.archive {
        return Err(UnpackError::TooLarge.into());
    }
    let path = dir.join(DB_FILE);
    // Inflating is CPU and disk work of up to seconds: off the async threads, on its own copy.
    let (owned, bounds, target) = (zip.to_vec(), *limits, path.clone());
    let extracted = tokio::task::spawn_blocking(move || extract(&owned, &bounds, &target))
        .await
        .map_err(std::io::Error::other)?;
    let (metadata, bytes) = match extracted {
        Ok(extracted) => extracted,
        Err(error) => {
            remove_partial(&path).await?;
            return Err(error);
        }
    };
    let migrations = match inspect(&path).await {
        Ok(migrations) => migrations,
        Err(error) => {
            tokio::fs::remove_file(&path).await?;
            return Err(error.into());
        }
    };
    tokio::fs::write(dir.join(METADATA_FILE), &bytes).await?;
    Ok(Unpacked {
        metadata,
        migrations,
    })
}

/// Reads and checks the metadata, then inflates the database into `db_path`: an encrypted
/// upload is refused before any of its database is inflated.
fn extract(
    zip: &[u8],
    limits: &Limits,
    db_path: &Path,
) -> Result<(Metadata, Vec<u8>), BudgetFileError> {
    let mut archive = Archive::open(zip, limits)?;
    let bytes = archive.metadata()?;
    let metadata = Metadata::from_slice(&bytes).map_err(|_| UnpackError::InvalidMetadata)?;
    // The server reads and writes budgets, which it cannot do through a key only clients hold.
    if metadata.encrypt_key_id.is_some() {
        return Err(UnpackError::Encrypted.into());
    }
    archive.inflate_db(db_path, limits.total.saturating_sub(bytes.len() as u64))?;
    Ok((metadata, bytes))
}

/// Removes what a refused upload may have left of its database.
async fn remove_partial(path: &Path) -> std::io::Result<()> {
    match tokio::fs::remove_file(path).await {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Opens the written database read-only and checks it is a sound budget database with a
/// migration set this release understands. Any failure to read it is the upload's fault.
async fn inspect(path: &Path) -> Result<MigrationSet, UnpackError> {
    let db = open(path, OpenMode::ReadOnly)
        .await
        .map_err(|_| UnpackError::CorruptDatabase)?;
    let result = inspect_open(&db).await;
    db.close().await.map_err(|_| UnpackError::CorruptDatabase)?;
    result
}

async fn inspect_open(db: &DatabaseConnection) -> Result<MigrationSet, UnpackError> {
    let text = |sql: &'static str| async move {
        db.query_one_raw(Statement::from_string(DbBackend::Sqlite, sql))
            .await
            .ok()
            .flatten()
            .and_then(|row| row.try_get_by_index::<String>(0).ok())
    };
    if text("PRAGMA quick_check(1)").await.as_deref() != Some("ok") {
        return Err(UnpackError::CorruptDatabase);
    }
    let has_migrations =
        text("SELECT name FROM sqlite_master WHERE type = 'table' AND name = '__migrations__'");
    if has_migrations.await.is_none() {
        return Err(UnpackError::NotBudget);
    }
    let applied = applied_migrations(db)
        .await
        .map_err(|_| UnpackError::CorruptDatabase)?;
    Ok(classify(&applied)?)
}
