use sea_orm::{ConnectionTrait, DbBackend, DbErr, Statement};

use crate::Message;

// Upstream's statement: the newest deferred message of a cell replaces an older one.
const DEFER: &str = "INSERT INTO messages_pending (timestamp, dataset, row, column, value) \
     VALUES (?, ?, ?, ?, ?) \
     ON CONFLICT(dataset, row, column) DO UPDATE \
       SET timestamp = excluded.timestamp, value = excluded.value \
       WHERE excluded.timestamp > messages_pending.timestamp";

const DROP_STALE: &str = "DELETE FROM messages_pending WHERE EXISTS \
     (SELECT 1 FROM messages_crdt c WHERE c.dataset = messages_pending.dataset \
        AND c.row = messages_pending.row AND c.column = messages_pending.column \
        AND c.timestamp > messages_pending.timestamp)";

/// Keeps a message that names schema this budget lacks, for replay after a migration adds it.
pub(crate) async fn defer<C: ConnectionTrait>(
    db: &C,
    message: &Message,
    value: &str,
) -> Result<(), DbErr> {
    let values = [
        message.timestamp.to_string().into(),
        message.dataset.as_str().into(),
        message.row.as_str().into(),
        message.column.as_str().into(),
        value.into(),
    ];
    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Sqlite,
        DEFER,
        values,
    ))
    .await?;
    Ok(())
}

/// Forgets deferred messages a later logged write of the same cell has overtaken.
pub(crate) async fn drop_stale_pending<C: ConnectionTrait>(db: &C) -> Result<(), DbErr> {
    db.execute_raw(Statement::from_string(DbBackend::Sqlite, DROP_STALE))
        .await?;
    Ok(())
}
