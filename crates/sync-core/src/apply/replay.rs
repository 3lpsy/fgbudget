use fgbudget_actual_orm::message_pending::{Column, Entity, Model};
use fgbudget_sync_values::deserialize;
use sea_orm::{ConnectionTrait, EntityTrait, QueryOrder};

use super::write::{Writer, is_refusal};
use crate::{Schema, SyncError, sql};

enum Replayed {
    Applied,
    /// Still names schema or a value format this release lacks: stays pending.
    Unknown,
    Refused,
}

/// Applies deferred messages whose schema the budget has since gained, as a client does after
/// its migrations. Returns how many were applied.
pub(crate) async fn replay_pending<C: ConnectionTrait>(
    db: &C,
    schema: &Schema,
) -> Result<usize, SyncError> {
    sql::drop_stale_pending(db).await?;
    // Timestamp order gives last write wins per cell.
    let mut waiting = Entity::find()
        .order_by_asc(Column::Timestamp)
        .all(db)
        .await?;
    let mut writer = Writer::new(schema, true);
    let mut applied = 0;
    // A refused write can need a sibling cell first, so retry while a pass makes progress.
    loop {
        let mut refused = Vec::new();
        for pending in &waiting {
            match replay_one(db, schema, &mut writer, pending).await? {
                Replayed::Applied => {
                    applied += 1;
                    forget(db, pending).await?;
                }
                Replayed::Unknown => {}
                Replayed::Refused => refused.push(pending.clone()),
            }
        }
        if refused.is_empty() || refused.len() == waiting.len() {
            // What no pass could write is dropped, as upstream drops it; the log keeps it.
            for pending in &refused {
                forget(db, pending).await?;
            }
            return Ok(applied);
        }
        waiting = refused;
    }
}

async fn replay_one<'a, C: ConnectionTrait>(
    db: &C,
    schema: &'a Schema,
    writer: &mut Writer<'a>,
    pending: &Model,
) -> Result<Replayed, SyncError> {
    let (Ok(value), Some(cell)) = (
        deserialize(&pending.value),
        schema.cell(&pending.dataset, &pending.col),
    ) else {
        return Ok(Replayed::Unknown);
    };
    match writer.write_cell(db, cell, &pending.row, &value).await {
        Ok(()) => Ok(Replayed::Applied),
        Err(error) if is_refusal(&error) => Ok(Replayed::Refused),
        Err(error) => Err(error.into()),
    }
}

async fn forget<C: ConnectionTrait>(db: &C, pending: &Model) -> Result<(), SyncError> {
    let key = (
        pending.dataset.clone(),
        pending.row.clone(),
        pending.col.clone(),
    );
    Entity::delete_by_id(key).exec(db).await?;
    Ok(())
}
