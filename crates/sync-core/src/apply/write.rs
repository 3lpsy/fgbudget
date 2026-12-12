use fgbudget_sync_values::Value;
use sea_orm::{ConnectionTrait, DbErr};

use crate::schema::{Cell, Schema};
use crate::{Message, SyncError, sql};

/// A dataset that is `metadata.json`, not a table: `row` is the key, the value its content.
pub(crate) const PREFS: &str = "prefs";
/// A dataset upstream dropped. Its messages are logged and nothing else.
const LEGACY_CELLS: &str = "spreadsheet_cells";

pub(super) enum Written {
    Cell,
    Pref,
    Ignored,
    Deferred,
}

/// Writes messages to their cells.
pub(super) struct Writer<'a> {
    schema: &'a Schema,
    /// A peer's message may name schema this budget lacks; the server's own may not.
    is_remote: bool,
}

impl<'a> Writer<'a> {
    pub(super) fn new(schema: &'a Schema, is_remote: bool) -> Self {
        Self { schema, is_remote }
    }

    pub(super) async fn write<C: ConnectionTrait>(
        &mut self,
        db: &C,
        message: &Message,
        encoded: &str,
    ) -> Result<Written, SyncError> {
        if message.dataset == PREFS {
            return Ok(match message.value {
                Value::Unknown(_) => Written::Ignored,
                _ => Written::Pref,
            });
        }
        if message.dataset == LEGACY_CELLS {
            return Ok(Written::Ignored);
        }
        let cell = match (
            &message.value,
            self.schema.cell(&message.dataset, &message.column),
        ) {
            (Value::Unknown(_), _) | (_, None) => return self.defer(db, message, encoded).await,
            (_, Some(cell)) => cell,
        };
        match self
            .write_cell(db, cell, &message.row, &message.value)
            .await
        {
            Ok(()) => Ok(Written::Cell),
            Err(error) if is_refusal(&error) && self.is_remote => {
                self.defer(db, message, encoded).await
            }
            Err(error) if is_refusal(&error) => Err(SyncError::Refused(error)),
            Err(error) => Err(error.into()),
        }
    }

    /// Updates the row, or inserts it when there was none to update: one statement for a
    /// row that exists, where asking first would take two.
    pub(super) async fn write_cell<C: ConnectionTrait>(
        &mut self,
        db: &C,
        cell: Cell<'a>,
        row: &str,
        value: &Value,
    ) -> Result<(), DbErr> {
        if !sql::update_cell(db, cell, row, value).await? {
            sql::insert_cell(db, cell, row, value).await?;
        }
        Ok(())
    }

    async fn defer<C: ConnectionTrait>(
        &self,
        db: &C,
        message: &Message,
        encoded: &str,
    ) -> Result<Written, SyncError> {
        if !self.is_remote {
            return Err(SyncError::UnknownColumn {
                table: message.dataset.clone(),
                column: message.column.clone(),
            });
        }
        sql::defer(db, message, encoded).await?;
        Ok(Written::Deferred)
    }
}

/// A failure that repeats on every attempt, upstream's list: the statement was refused and
/// the transaction is still whole. Anything else may be transient and fails the batch.
pub(super) fn is_refusal(error: &DbErr) -> bool {
    let text = error.to_string().to_ascii_lowercase();
    [
        "constraint failed",
        "datatype mismatch",
        "cannot store",
        "generated column",
        "string or blob too big",
    ]
    .iter()
    .any(|reason| text.contains(reason))
}
