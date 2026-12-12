use std::io::{Cursor, Write};
use std::path::Path;

use fgbudget_actual_orm::{kvcache, kvcache_key};
use sea_orm::{DatabaseConnection, DbErr, EntityTrait};
use zip::{CompressionMethod, DateTime, ZipWriter, write::SimpleFileOptions};

use crate::error::BudgetFileError;
use crate::layout::{DB_FILE, METADATA_FILE};
use crate::metadata::Metadata;

/// Empties the two cache tables, as a client does before it uploads: they hold derived values
/// that another client must not trust.
pub async fn clear_cache(db: &DatabaseConnection) -> Result<(), DbErr> {
    kvcache::Entity::delete_many().exec(db).await?;
    kvcache_key::Entity::delete_many().exec(db).await?;
    Ok(())
}

/// Packs a budget for download: `db.sqlite` then `metadata.json` at the root of a zip, the
/// metadata with `resetClock` true. The same input always gives the same bytes.
pub fn pack(db: &[u8], metadata: &Metadata) -> Result<Vec<u8>, BudgetFileError> {
    let metadata = Metadata {
        reset_clock: Some(true),
        ..metadata.clone()
    };
    // A fixed time and mode: nothing of the packing host or moment enters the archive.
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .last_modified_time(DateTime::default())
        .unix_permissions(0o644);
    let zip_error = |error: zip::result::ZipError| BudgetFileError::Zip(error.to_string());

    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file(DB_FILE, options).map_err(zip_error)?;
    zip.write_all(db)?;
    zip.start_file(METADATA_FILE, options).map_err(zip_error)?;
    zip.write_all(&metadata.to_vec()?)?;
    Ok(zip.finish().map_err(zip_error)?.into_inner())
}

/// Packs the budget in `dir`. Close its database first, so the file on disk is whole. The
/// compression runs off the async threads: a large budget takes seconds of CPU.
pub async fn pack_dir(dir: &Path) -> Result<Vec<u8>, BudgetFileError> {
    let db = tokio::fs::read(dir.join(DB_FILE)).await?;
    let metadata = Metadata::read(dir).await?;
    tokio::task::spawn_blocking(move || pack(&db, &metadata))
        .await
        .map_err(std::io::Error::other)?
}
