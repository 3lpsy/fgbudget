use std::path::Path;

use fgbudget_sqlite::tuned;

use sea_orm::sqlx::{
    ConnectOptions,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions},
};
use sea_orm::{DatabaseConnection, DbErr, SqlxSqliteConnector};
use sea_orm_migration::MigratorTrait;

use crate::Migrator;

/// Opens the database file and brings its schema up to date.
pub async fn connect(path: &Path) -> Result<DatabaseConnection, DbErr> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| DbErr::Custom(e.to_string()))?;
    }
    // WAL: readers never wait for the writer, and a commit is one sync. Statement logging
    // would put bound values, token hashes among them, in the log.
    let options = tuned(
        SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .foreign_keys(true)
            .disable_statement_logging(),
    );
    let pool = SqlitePoolOptions::new()
        .max_connections(4)
        .connect_with(options)
        .await
        .map_err(|e| DbErr::Custom(e.to_string()))?;
    let mut db = SqlxSqliteConnector::from_sqlx_sqlite_pool(pool);
    // Timing only: a slow statement is warned about and traced, never quoted.
    db.set_metric_callback(|info| fgbudget_trace_context::database_query(info.elapsed));
    Migrator::up(&db, None).await?;
    Ok(db)
}

/// Opens a database file that exists, as it is: nothing is created and no migration runs.
/// For a tool that only reads a server's database, or a copy of one.
pub async fn open_existing(path: &Path) -> Result<DatabaseConnection, DbErr> {
    let options = tuned(
        SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(false)
            .foreign_keys(true)
            .disable_statement_logging(),
    );
    let pool = SqlitePoolOptions::new()
        .max_connections(2)
        .connect_with(options)
        .await
        .map_err(|e| DbErr::Custom(e.to_string()))?;
    Ok(SqlxSqliteConnector::from_sqlx_sqlite_pool(pool))
}
