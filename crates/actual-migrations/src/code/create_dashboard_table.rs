use sea_orm::{ConnectionTrait, DatabaseConnection, DatabaseTransaction, DbErr, TransactionTrait};
use serde_json::json;
use uuid::Uuid;

use super::default_dashboard::{DEFAULT_WIDGETS, REPORT_ERA_WIDGETS, Widget};
use super::statement::statement;

const TABLE: &str = "
      CREATE TABLE dashboard
        (id TEXT PRIMARY KEY,
         type TEXT,
         width INTEGER,
         height INTEGER,
         x INTEGER,
         y INTEGER,
         meta TEXT,
         tombstone INTEGER DEFAULT 0);
    ";

/// 1722804019000: the dashboard table and its first widgets. A budget with no custom report gets
/// the default dashboard; one with reports gets three cards and a widget per report.
pub(super) async fn run(db: &DatabaseConnection) -> Result<(), DbErr> {
    let txn = db.begin().await?;
    let reports = txn
        .query_all_raw(statement(
            "SELECT id FROM custom_reports WHERE tombstone = 0 ORDER BY name COLLATE NOCASE ASC",
            [],
        ))
        .await?;
    txn.execute_unprepared(TABLE).await?;

    if reports.is_empty() {
        for widget in &DEFAULT_WIDGETS {
            insert(&txn, widget, widget.meta.map(str::to_owned)).await?;
        }
        return txn.commit().await;
    }
    for widget in &REPORT_ERA_WIDGETS {
        insert(&txn, widget, None).await?;
    }
    for (index, report) in (0_i64..).zip(&reports) {
        let id: String = report.try_get_by_index(0)?;
        let widget = Widget {
            kind: "custom-report",
            width: 4,
            height: 2,
            x: (index * 4) % 12,
            y: 2 + (index / 3) * 2,
            meta: None,
        };
        insert(&txn, &widget, Some(json!({ "id": id }).to_string())).await?;
    }
    txn.commit().await
}

async fn insert(
    txn: &DatabaseTransaction,
    widget: &Widget,
    meta: Option<String>,
) -> Result<(), DbErr> {
    txn.execute_raw(statement(
        "INSERT INTO dashboard (id, type, width, height, x, y, meta) VALUES (?, ?, ?, ?, ?, ?, ?)",
        [
            Uuid::new_v4().to_string().into(),
            widget.kind.into(),
            widget.width.into(),
            widget.height.into(),
            widget.x.into(),
            widget.y.into(),
            meta.into(),
        ],
    ))
    .await
    .map(|_| ())
}
