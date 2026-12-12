use fgbudget_actual_orm::message_crdt;
use fgbudget_hlc::Timestamp;
use sea_orm::{ActiveValue::Set, DatabaseConnection, EntityTrait, TransactionTrait};

use crate::clock::{Clock, write_clock};
use crate::error::BudgetFileError;
use crate::metadata::Metadata;

/// One row of a sync group's message log. `value` is the encoded string, such as `S:name`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogMessage {
    pub timestamp: Timestamp,
    pub dataset: String,
    pub row: String,
    pub column: String,
    pub value: String,
}

/// The sync state a downloaded file must carry to agree with the server at once.
#[derive(Debug, Clone, Copy)]
pub struct SyncState<'a> {
    /// The whole log of the file's sync group, in timestamp order.
    pub messages: &'a [LogMessage],
    /// The server's clock, with the trie over exactly `messages`.
    pub clock: &'a Clock,
}

/// SQLite's bound-variable ceiling is 32766; five columns a row leaves room to spare.
const ROWS_PER_INSERT: usize = 1000;

/// Makes a budget self-consistent for download: `messages_crdt` becomes the log, `messages_clock`
/// the server's clock and trie, and the metadata's next `since` the clock's timestamp, so a
/// client's first sync has nothing to fetch and its trie already matches the server's.
pub async fn write_sync_state(
    db: &DatabaseConnection,
    metadata: &mut Metadata,
    state: &SyncState<'_>,
) -> Result<(), BudgetFileError> {
    let txn = db.begin().await?;
    message_crdt::Entity::delete_many().exec(&txn).await?;
    for rows in state.messages.chunks(ROWS_PER_INSERT) {
        let rows = rows.iter().map(|message| message_crdt::ActiveModel {
            timestamp: Set(message.timestamp.to_string()),
            dataset: Set(message.dataset.clone()),
            row: Set(message.row.clone()),
            column: Set(message.column.clone()),
            value: Set(message.value.clone()),
            ..Default::default()
        });
        message_crdt::Entity::insert_many(rows)
            .exec_without_returning(&txn)
            .await?;
    }
    write_clock(&txn, state.clock).await?;
    txn.commit().await?;

    metadata.last_synced_timestamp = Some(state.clock.timestamp.to_string());
    metadata.reset_clock = Some(true);
    Ok(())
}
