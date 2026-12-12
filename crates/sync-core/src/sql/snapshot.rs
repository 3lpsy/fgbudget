use std::path::Path;

use sea_orm::{ConnectionTrait, DbBackend, DbErr, Statement};

/// Writes a consistent, compacted copy of the open database to a new file.
pub(crate) async fn vacuum_into<C: ConnectionTrait>(db: &C, target: &Path) -> Result<(), DbErr> {
    let target = target
        .to_str()
        .ok_or_else(|| DbErr::Custom("the snapshot path is not UTF-8".to_owned()))?;
    let statement =
        Statement::from_sql_and_values(DbBackend::Sqlite, "VACUUM INTO ?", [target.into()]);
    db.execute_raw(statement).await?;
    Ok(())
}
