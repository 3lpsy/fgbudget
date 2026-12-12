use std::path::Path;

use sea_orm::{ConnectionTrait, DbBackend, Statement};

use crate::QueryError;
use crate::validate::ensure;

/// Writes a consistent, compacted copy of the open server database to a new file, while
/// others read and write it: SQLite takes the copy from one read transaction. The file must
/// not exist yet.
pub async fn snapshot_database<C: ConnectionTrait>(
    db: &C,
    target: &Path,
) -> Result<(), QueryError> {
    let target = target.to_str();
    ensure(target.is_some(), "the snapshot path is not UTF-8")?;
    let statement = Statement::from_sql_and_values(
        DbBackend::Sqlite,
        "VACUUM INTO ?",
        [target.unwrap_or_default().into()],
    );
    db.execute_raw(statement).await?;
    Ok(())
}
