use std::collections::{HashMap, HashSet};

use fgbudget_actual_orm::message_crdt::{Column, Entity};
use sea_orm::{
    ColumnTrait, Condition, ConnectionTrait, DbErr, EntityTrait, QueryFilter, QuerySelect,
};

use crate::Message;

/// A message the log does not hold yet. `is_old` when the log has a later one for its cell.
pub(super) struct Fresh<'a> {
    pub message: &'a Message,
    pub is_old: bool,
}

// Bound variables per statement stay far below SQLite's limit, and the OR chain shallow.
const TIMESTAMPS_PER_QUERY: usize = 500;
const CELLS_PER_QUERY: usize = 100;

type CellKey<'a> = (&'a str, &'a str, &'a str);

/// Drops what is logged already and marks what is older than the log, then sorts by
/// timestamp, the order in which the cells are written. Returns the duplicate count too.
pub(super) async fn compare<'a, C: ConnectionTrait>(
    db: &C,
    messages: &'a [Message],
) -> Result<(Vec<Fresh<'a>>, usize), DbErr> {
    let mut seen = HashSet::new();
    let unique: Vec<(&Message, String)> = messages
        .iter()
        .filter(|message| seen.insert(message.timestamp))
        .map(|message| (message, message.timestamp.to_string()))
        .collect();

    // The log's key is the timestamp alone, so a logged timestamp is a duplicate in any cell.
    let mut logged: HashSet<String> = HashSet::new();
    for chunk in unique.chunks(TIMESTAMPS_PER_QUERY) {
        let timestamps = chunk.iter().map(|(_, timestamp)| timestamp.as_str());
        let found = Entity::find()
            .select_only()
            .column(Column::Timestamp)
            .filter(Column::Timestamp.is_in(timestamps))
            .into_tuple::<String>()
            .all(db)
            .await?;
        logged.extend(found);
    }
    let unlogged: Vec<(&Message, String)> = unique
        .into_iter()
        .filter(|(_, timestamp)| !logged.contains(timestamp))
        .collect();
    let duplicates = messages.len() - unlogged.len();

    let latest = latest_logged(db, &unlogged).await?;
    let mut fresh: Vec<Fresh<'a>> = unlogged
        .into_iter()
        .map(|(message, timestamp)| Fresh {
            is_old: latest
                .get(&cell_key(message))
                .is_some_and(|logged| *logged > timestamp),
            message,
        })
        .collect();
    fresh.sort_by_key(|fresh| fresh.message.timestamp);
    Ok((fresh, duplicates))
}

/// The latest logged timestamp of every cell the messages name.
async fn latest_logged<'a, C: ConnectionTrait>(
    db: &C,
    messages: &[(&'a Message, String)],
) -> Result<HashMap<(String, String, String), String>, DbErr> {
    let cells: HashSet<CellKey<'a>> = messages
        .iter()
        .map(|(message, _)| {
            (
                message.dataset.as_str(),
                message.row.as_str(),
                message.column.as_str(),
            )
        })
        .collect();
    let cells: Vec<CellKey<'a>> = cells.into_iter().collect();
    let mut latest = HashMap::new();
    for chunk in cells.chunks(CELLS_PER_QUERY) {
        let any = chunk
            .iter()
            .fold(Condition::any(), |any, (dataset, row, column)| {
                any.add(
                    Condition::all()
                        .add(Column::Dataset.eq(*dataset))
                        .add(Column::Row.eq(*row))
                        .add(Column::Column.eq(*column)),
                )
            });
        let rows = Entity::find()
            .select_only()
            .column(Column::Dataset)
            .column(Column::Row)
            .column(Column::Column)
            .column_as(Column::Timestamp.max(), "latest")
            .filter(any)
            .group_by(Column::Dataset)
            .group_by(Column::Row)
            .group_by(Column::Column)
            .into_tuple::<(String, String, String, String)>()
            .all(db)
            .await?;
        for (dataset, row, column, timestamp) in rows {
            latest.insert((dataset, row, column), timestamp);
        }
    }
    Ok(latest)
}

fn cell_key(message: &Message) -> (String, String, String) {
    (
        message.dataset.clone(),
        message.row.clone(),
        message.column.clone(),
    )
}
