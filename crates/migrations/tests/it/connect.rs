use fgbudget_migrations::connect;
use sea_orm::{ConnectionTrait, DbBackend, Statement};

async fn pragma(db: &sea_orm::DatabaseConnection, name: &str) -> String {
    let row = db
        .query_one_raw(Statement::from_string(
            DbBackend::Sqlite,
            format!("PRAGMA {name}"),
        ))
        .await
        .unwrap()
        .unwrap();
    row.try_get_by_index::<String>(0)
        .or_else(|_| row.try_get_by_index::<i64>(0).map(|n| n.to_string()))
        .unwrap()
}

#[tokio::test]
async fn connect_creates_the_file_migrates_and_reopens_cleanly() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nested").join("server.db");

    let db = connect(&path).await.unwrap();
    assert_eq!(pragma(&db, "journal_mode").await, "wal");
    assert_eq!(pragma(&db, "foreign_keys").await, "1");
    assert_eq!(pragma(&db, "busy_timeout").await, "5000");
    db.close().await.unwrap();

    // A second start finds every migration applied and the tables in place.
    let db = connect(&path).await.unwrap();
    let tables = [
        "users",
        "sessions",
        "pending_openid_requests",
        "files",
        "file_access",
        "api_keys",
        "sync_messages",
        "sync_merkles",
        "live_copies",
        "bank_connections",
        "bank_account_links",
        "bank_setup_attempts",
        "bank_token_claims",
        "inbox_items",
        "receipts",
        "declared_rows",
        "declared_notices",
        "savings_goals",
        "account_kinds",
        "bank_requests",
        "transaction_merges",
        "distinct_transactions",
        "receipt_attempts",
        "assistant_conversations",
        "assistant_messages",
    ];
    for table in tables {
        let count = db
            .query_one_raw(Statement::from_sql_and_values(
                DbBackend::Sqlite,
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?",
                [table.into()],
            ))
            .await
            .unwrap()
            .unwrap()
            .try_get_by_index::<i64>(0)
            .unwrap();
        assert_eq!(count, 1, "{table} should exist");
    }
}
