use sea_orm::{DbBackend, Statement, Value};

/// A prepared statement. These migrations run against tables mid-migration, which no entity
/// describes, so they bind values to upstream's own SQL.
pub(super) fn statement<const N: usize>(sql: &str, values: [Value; N]) -> Statement {
    Statement::from_sql_and_values(DbBackend::Sqlite, sql, values)
}
