use fgbudget_file_store::FileId;
use fgbudget_orm::{DbConnection, file};
use fgbudget_queries::{QueryError, find_file};

/// Why a service cannot work on a budget file.
#[derive(Debug, thiserror::Error)]
pub enum FileError {
    /// No such file, or it is deleted, or it waits for an upload after a reset.
    #[error("no budget file with this id can be written")]
    NotFound,
    #[error(transparent)]
    Query(#[from] QueryError),
}

/// The file a service is asked to work on, with the id its lease is taken by. A deleted file
/// and one without a sync group are not found: neither has a live copy to write to.
pub async fn live_file(
    db: &DbConnection,
    file_id: &str,
) -> Result<(file::Model, FileId), FileError> {
    let file = find_file(db, file_id).await?.ok_or(FileError::NotFound)?;
    if file.deleted || file.group_id.is_none() {
        return Err(FileError::NotFound);
    }
    let id = FileId::parse(&file.id).map_err(|_| FileError::NotFound)?;
    Ok((file, id))
}
