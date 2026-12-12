use std::path::Path;

use fgbudget_sqlite::tuned;

use sea_orm::sqlx::{
    ConnectOptions,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
};
use sea_orm::{DatabaseConnection, DbErr, SqlxSqliteConnector};

/// How to open a budget database.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenMode {
    ReadOnly,
    ReadWrite,
    /// A copy written once, then packed or discarded: no journal and no sync, since a failure
    /// discards it and a pack reads it straight back.
    Scratch,
}

/// Opens an existing budget database. It never creates one: `create` and `unpack` do.
///
/// A rollback journal, never WAL: a client opens the downloaded file alone, with no `-wal`
/// beside it.
pub async fn open(path: &Path, mode: OpenMode) -> Result<DatabaseConnection, DbErr> {
    connect(match mode {
        OpenMode::ReadOnly => options(path).read_only(true),
        OpenMode::ReadWrite => options(path).journal_mode(SqliteJournalMode::Delete),
        OpenMode::Scratch => options(path)
            .journal_mode(SqliteJournalMode::Off)
            .synchronous(SqliteSynchronous::Off),
    })
    .await
}

/// Creates the database file for `create` to fill. Nothing is synced while it is built: a
/// half-built file is discarded, and `create` syncs the finished one.
pub(crate) async fn create_new(path: &Path) -> Result<DatabaseConnection, DbErr> {
    connect(
        options(path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Delete)
            .synchronous(SqliteSynchronous::Off),
    )
    .await
}

// Upstream's web client runs without foreign keys; statement logging would log budget data.
fn options(path: &Path) -> SqliteConnectOptions {
    tuned(
        SqliteConnectOptions::new()
            .filename(path)
            .foreign_keys(false)
            .disable_statement_logging(),
    )
}

/// One connection, so upstream's migration scripts keep the transactions they open. Search
/// folds text in SQL there, as an Actual client does.
async fn connect(options: SqliteConnectOptions) -> Result<DatabaseConnection, DbErr> {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .after_connect(|connection, _| Box::pin(fgbudget_text_fold::register(connection)))
        .connect_with(options)
        .await
        .map_err(|e| DbErr::Custom(e.to_string()))?;
    let mut db = SqlxSqliteConnector::from_sqlx_sqlite_pool(pool);
    // Timing only: a slow statement is warned about and traced, never quoted.
    db.set_metric_callback(|info| fgbudget_trace_context::database_query(info.elapsed));
    Ok(db)
}
