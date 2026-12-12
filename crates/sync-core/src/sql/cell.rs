use fgbudget_sync_values::Value;
use sea_orm::{ConnectionTrait, DbBackend, DbErr, Statement};

use crate::schema::{Cell, Table};

/// How many ids one lookup names: well under what SQLite binds in a statement.
const IDS_PER_LOOKUP: usize = 500;

/// Which of `ids` are rows of the table, tombstoned ones included.
pub(crate) async fn existing_rows<C: ConnectionTrait>(
    db: &C,
    table: Table<'_>,
    ids: &[&str],
) -> Result<Vec<String>, DbErr> {
    let mut found = Vec::new();
    for ids in ids.chunks(IDS_PER_LOOKUP) {
        let marks = vec!["?"; ids.len()].join(", ");
        let sql = format!("SELECT id FROM {} WHERE id IN ({marks})", table.quoted());
        let values: Vec<sea_orm::Value> = ids.iter().map(|id| (*id).into()).collect();
        let lookup = Statement::from_sql_and_values(DbBackend::Sqlite, sql, values);
        for row in db.query_all_raw(lookup).await? {
            found.push(row.try_get_by_index(0)?);
        }
    }
    Ok(found)
}

/// Sets one cell of a row. False when the row does not exist: nothing was written.
pub(crate) async fn update_cell<C: ConnectionTrait>(
    db: &C,
    cell: Cell<'_>,
    id: &str,
    value: &Value,
) -> Result<bool, DbErr> {
    let sql = format!(
        "UPDATE {} SET {} = ? WHERE id = ?",
        cell.table().quoted(),
        cell.quoted_column()
    );
    let done = db
        .execute_raw(statement(sql, [bind(value), id.into()]))
        .await?;
    Ok(done.rows_affected() > 0)
}

/// The first message for a row creates it; every other column takes its default.
pub(crate) async fn insert_cell<C: ConnectionTrait>(
    db: &C,
    cell: Cell<'_>,
    id: &str,
    value: &Value,
) -> Result<(), DbErr> {
    let sql = format!(
        "INSERT INTO {} (id, {}) VALUES (?, ?)",
        cell.table().quoted(),
        cell.quoted_column()
    );
    db.execute_raw(statement(sql, [id.into(), bind(value)]))
        .await?;
    Ok(())
}

fn statement<const N: usize>(sql: String, values: [sea_orm::Value; N]) -> Statement {
    Statement::from_sql_and_values(DbBackend::Sqlite, sql, values)
}

// A number binds as a double, as the desktop and API clients bind it: an INTEGER column stores
// 5, a TEXT column `5.0`. SQLite turns a NaN into NULL.
fn bind(value: &Value) -> sea_orm::Value {
    match value {
        Value::Number(number) => (*number).into(),
        Value::String(text) | Value::Unknown(text) => text.as_str().into(),
        Value::Null => sea_orm::Value::String(None),
    }
}
