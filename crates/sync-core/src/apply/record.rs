use fgbudget_actual_orm::message_crdt::{ActiveModel, Column, Entity};
use sea_orm::{
    ActiveValue::Set, ColumnTrait, ConnectionTrait, DbErr, EntityTrait, QueryFilter, QueryOrder,
    QuerySelect,
};

use crate::Message;

/// SQLite's bound-variable ceiling is 32766; five columns a row leaves room to spare.
const ROWS_PER_INSERT: usize = 1000;
/// Timestamps read at a time, so a long log never holds an async thread for long.
const TIMESTAMPS_PER_PAGE: usize = 10_000;

/// Appends messages to `messages_crdt`, each with its encoded value bound as text.
pub(super) async fn record<C: ConnectionTrait>(
    db: &C,
    messages: &[(&Message, String)],
) -> Result<(), DbErr> {
    for rows in messages.chunks(ROWS_PER_INSERT) {
        let rows = rows.iter().map(|(message, value)| ActiveModel {
            timestamp: Set(message.timestamp.to_string()),
            dataset: Set(message.dataset.clone()),
            row: Set(message.row.clone()),
            column: Set(message.column.clone()),
            value: Set(value.clone()),
            ..Default::default()
        });
        Entity::insert_many(rows).exec_without_returning(db).await?;
    }
    Ok(())
}

/// The timestamp of every message the budget's own log holds, in order.
pub(crate) async fn logged_timestamps<C: ConnectionTrait>(db: &C) -> Result<Vec<String>, DbErr> {
    let mut timestamps: Vec<String> = Vec::new();
    loop {
        let mut page = Entity::find()
            .select_only()
            .column(Column::Timestamp)
            .order_by_asc(Column::Timestamp)
            .limit(TIMESTAMPS_PER_PAGE as u64);
        if let Some(last) = timestamps.last() {
            page = page.filter(Column::Timestamp.gt(last.as_str()));
        }
        let page: Vec<String> = page.into_tuple().all(db).await?;
        let is_last = page.len() < TIMESTAMPS_PER_PAGE;
        timestamps.extend(page);
        if is_last {
            return Ok(timestamps);
        }
    }
}
