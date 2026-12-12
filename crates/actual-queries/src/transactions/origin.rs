use std::collections::{HashMap, HashSet};

use fgbudget_actual_orm::{message_clock, message_crdt};
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QuerySelect};

use crate::QueryError;

/// The most transactions one call asks about.
const MAX_ROWS: usize = 100;
/// A timestamp ends with the 16 characters of the node that wrote it.
const NODE_CHARS: usize = 16;

fn node(timestamp: &str) -> Option<&str> {
    timestamp.get(timestamp.len().checked_sub(NODE_CHARS)?..)
}

/// The timestamp of the stored clock, read from its JSON without parsing the merkle trie.
fn clock_stamp(clock: &str) -> Option<&str> {
    let (_, rest) = clock.split_once("\"timestamp\":\"")?;
    rest.split_once('"').map(|(stamp, _)| stamp)
}

/// Which of these transactions another node than this budget's own first wrote: an Actual
/// client entered them. A transaction the log does not hold (it came with an uploaded file)
/// is not among them.
pub async fn entered_elsewhere<C: ConnectionTrait>(
    db: &C,
    ids: &[String],
) -> Result<HashSet<String>, QueryError> {
    let ids = &ids[..ids.len().min(MAX_ROWS)];
    let clock = message_clock::Entity::find_by_id(1).one(db).await?;
    let clock = clock.and_then(|row| row.clock);
    let Some(own) = clock.as_deref().and_then(clock_stamp).and_then(node) else {
        return Ok(HashSet::new());
    };
    // The message that set the account is the one that made the row.
    let written: Vec<(String, String)> = message_crdt::Entity::find()
        .select_only()
        .column(message_crdt::Column::Row)
        .column(message_crdt::Column::Timestamp)
        .filter(message_crdt::Column::Dataset.eq("transactions"))
        .filter(message_crdt::Column::Column.eq("acct"))
        .filter(message_crdt::Column::Row.is_in(ids.iter().cloned()))
        .into_tuple()
        .all(db)
        .await?;
    let mut first: HashMap<String, String> = HashMap::new();
    for (row, timestamp) in written {
        let earliest = first.entry(row).or_insert_with(|| timestamp.clone());
        if timestamp < *earliest {
            *earliest = timestamp;
        }
    }
    Ok(first
        .into_iter()
        .filter(|(_, timestamp)| node(timestamp).is_some_and(|node| node != own))
        .map(|(row, _)| row)
        .collect())
}
