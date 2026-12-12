use sea_orm::{ConnectionTrait, DatabaseConnection, DbErr, TransactionTrait};
use uuid::Uuid;

use super::statement::statement;

const PAGES_TABLE: &str = "
      CREATE TABLE dashboard_pages
        (id TEXT PRIMARY KEY,
         name TEXT,
         tombstone INTEGER DEFAULT 0);
    ";

const PAGE_COLUMN: &str = "
      ALTER TABLE dashboard ADD COLUMN dashboard_page_id TEXT;
    ";

/// 1765518577215: dashboard pages, with one page named `Main` that takes every existing widget.
pub(super) async fn run(db: &DatabaseConnection) -> Result<(), DbErr> {
    let txn = db.begin().await?;
    txn.execute_unprepared(PAGES_TABLE).await?;
    txn.execute_unprepared(PAGE_COLUMN).await?;
    let page = Uuid::new_v4().to_string();
    txn.execute_raw(statement(
        "INSERT INTO dashboard_pages (id, name) VALUES (?, ?)",
        [page.clone().into(), "Main".into()],
    ))
    .await?;
    txn.execute_raw(statement(
        "UPDATE dashboard SET dashboard_page_id = ?",
        [page.into()],
    ))
    .await?;
    txn.commit().await
}
