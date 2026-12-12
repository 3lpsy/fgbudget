use sea_orm::{
    DatabaseConnection, DatabaseTransaction, DbErr, SqliteTransactionMode, TransactionOptions,
    TransactionTrait,
};

/// The connection every crate passes around: the pool `fgbudget_migrations::connect` returns.
pub type DbConnection = DatabaseConnection;

/// Begins a transaction that will write. IMMEDIATE takes the write lock up front: a deferred
/// transaction that reads first fails at once, ignoring the busy timeout, if another writer commits.
pub async fn begin_write(db: &DbConnection) -> Result<DatabaseTransaction, DbErr> {
    db.begin_with_options(TransactionOptions {
        sqlite_transaction_mode: Some(SqliteTransactionMode::Immediate),
        ..Default::default()
    })
    .await
}
