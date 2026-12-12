use sea_orm::{ConnectionTrait, DbBackend, DbErr, Statement};

const TABLE_COLUMNS: &str = "SELECT m.name, p.name FROM sqlite_master m \
     JOIN pragma_table_info(m.name) p WHERE m.type = 'table'";

/// Every `(table, column)` of the database. Views are left out: sync writes tables.
pub(crate) async fn table_columns<C: ConnectionTrait>(
    db: &C,
) -> Result<Vec<(String, String)>, DbErr> {
    let rows = db
        .query_all_raw(Statement::from_string(DbBackend::Sqlite, TABLE_COLUMNS))
        .await?;
    let mut columns = Vec::with_capacity(rows.len());
    for row in rows {
        let table: String = row.try_get_by_index(0)?;
        let column: String = row.try_get_by_index(1)?;
        columns.push((table, column));
    }
    Ok(columns)
}
