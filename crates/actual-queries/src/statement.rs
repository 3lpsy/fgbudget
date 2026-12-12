use sea_orm::{DbBackend, Statement, Value};

/// A prepared statement on the budget's SQLite. Every value is bound; the text is a constant
/// or assembled from constants.
pub(crate) fn statement(sql: impl Into<String>, values: Vec<Value>) -> Statement {
    Statement::from_sql_and_values(DbBackend::Sqlite, sql, values)
}
