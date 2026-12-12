use std::path::Path;

use fgbudget_sqlite::tuned;
use log::LevelFilter;
use sea_orm::sqlx::sqlite::{
    SqliteAutoVacuum, SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions,
    SqliteSynchronous,
};
use sea_orm::sqlx::{self, ConnectOptions};

use crate::StoreError;

/// Records in arrival order, and the target, message and fields of each indexed by trigram
/// so a search for any three characters or more reads the index, not the table.
const SCHEMA: [&str; 9] = [
    "CREATE TABLE IF NOT EXISTS record (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        at_ms INTEGER NOT NULL,
        level INTEGER NOT NULL,
        target TEXT NOT NULL,
        message TEXT NOT NULL,
        request_id TEXT,
        fields TEXT NOT NULL
    )",
    "CREATE INDEX IF NOT EXISTS record_at ON record (at_ms, id)",
    "CREATE INDEX IF NOT EXISTS record_request ON record (request_id) WHERE request_id IS NOT NULL",
    // The index a file made before targets were searched: dropped, then built again below.
    "DROP TRIGGER IF EXISTS record_text_added",
    "DROP TRIGGER IF EXISTS record_text_removed",
    "DROP TABLE IF EXISTS record_text",
    "CREATE VIRTUAL TABLE IF NOT EXISTS record_search USING fts5(
        target, message, fields, content = 'record', content_rowid = 'id', tokenize = 'trigram'
    )",
    "CREATE TRIGGER IF NOT EXISTS record_search_added AFTER INSERT ON record BEGIN
        INSERT INTO record_search (rowid, target, message, fields)
        VALUES (new.id, new.target, new.message, new.fields);
    END",
    "CREATE TRIGGER IF NOT EXISTS record_search_removed AFTER DELETE ON record BEGIN
        INSERT INTO record_search (record_search, rowid, target, message, fields)
        VALUES ('delete', old.id, old.target, old.message, old.fields);
    END",
];

const HAS_INDEX: &str =
    "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = 'record_search'";

/// What the write-ahead log is cut back to after a checkpoint, so one large write does not
/// leave its size beside the file.
const WAL_LIMIT_BYTES: u64 = 16 * 1024 * 1024;

/// The log kept in one SQLite file. Cheap to share: it is a small pool.
#[derive(Debug, Clone)]
pub struct LogStore {
    pub(crate) pool: SqlitePool,
}

impl LogStore {
    /// Opens the file, creating it and its schema when new.
    pub async fn open(path: &Path) -> Result<Self, StoreError> {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            tokio::fs::create_dir_all(parent).await?;
        }
        // WAL: a reader never waits for the writer. A statement logged from here would be
        // written back into this file, so none is. Losing the last batch to a power cut is
        // an acceptable price for one sync a checkpoint.
        let options = tuned(
            SqliteConnectOptions::new()
                .filename(path)
                .create_if_missing(true)
                .journal_mode(SqliteJournalMode::Wal)
                .auto_vacuum(SqliteAutoVacuum::Incremental),
        )
        .synchronous(SqliteSynchronous::Normal)
        .pragma("journal_size_limit", WAL_LIMIT_BYTES.to_string())
        .disable_statement_logging();
        // A slow acquire would be warned about and that line stored here too.
        let pool = SqlitePoolOptions::new()
            .max_connections(3)
            .acquire_slow_level(LevelFilter::Off)
            .connect_with(options)
            .await?;
        let indexed: i64 = sqlx::query_scalar(HAS_INDEX).fetch_one(&pool).await?;
        for statement in SCHEMA {
            sqlx::query(statement).execute(&pool).await?;
        }
        // A file kept from before the index held targets has records the new one lacks.
        if indexed == 0 {
            sqlx::query("INSERT INTO record_search (record_search) VALUES ('rebuild')")
                .execute(&pool)
                .await?;
        }
        Ok(Self { pool })
    }

    /// Closes the file's connections; the write-ahead log is folded back into it.
    pub async fn close(&self) {
        self.pool.close().await;
    }
}
