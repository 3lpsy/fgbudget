use chrono::{DateTime, Utc};
use fgbudget_orm::receipt::{Column, Entity};
use sea_orm::{
    ColumnTrait, ConnectionTrait, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder, QuerySelect,
};

use crate::QueryError;
use crate::validate::{ensure, is_id};

pub struct ReceiptStats {
    pub received: u64,
    pub waiting: u64,
    pub last_received_at: Option<DateTime<Utc>>,
}

/// The legacy inbox reads only counts and the arrival time, even for large archived receipts.
pub async fn receipt_stats(
    db: &impl ConnectionTrait,
    file_id: &str,
) -> Result<ReceiptStats, QueryError> {
    ensure(is_id(file_id), "file id is malformed")?;
    let rows = Entity::find().filter(Column::FileId.eq(file_id));
    let received = rows.clone().count(db).await?;
    let waiting = rows
        .clone()
        .filter(Column::State.eq("waiting"))
        .count(db)
        .await?;
    let last_received_at = rows
        .select_only()
        .column(Column::ReceivedAt)
        .order_by_desc(Column::ReceivedAt)
        .into_tuple::<DateTime<Utc>>()
        .one(db)
        .await?;
    Ok(ReceiptStats {
        received,
        waiting,
        last_received_at,
    })
}
