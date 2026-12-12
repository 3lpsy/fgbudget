use fgbudget_sync_core::Change;
use fgbudget_sync_values::Value;
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter};

use super::row::live_schedule;
use crate::base::{ChangeError, ensure_id, live_transaction, opt_text, text, update};

/// Links a transaction to a schedule, or unlinks it: what the rule's action does on import.
pub async fn link_schedule<C: ConnectionTrait>(
    db: &C,
    transaction_id: &str,
    schedule_id: Option<&str>,
) -> Result<Vec<Change>, ChangeError> {
    live_transaction(db, transaction_id).await?;
    if let Some(id) = schedule_id {
        live_schedule(db, id).await?;
    }
    let columns = vec![("schedule", opt_text(schedule_id))];
    Ok(vec![update("transactions", transaction_id, columns)])
}

/// Links transactions to schedules, as `(transaction, schedule)` pairs, after one read: ids
/// that name no live transaction are passed over, as a series may rest on rows deleted since.
/// The schedules may be ones the same emit creates.
pub async fn link_schedules<C: ConnectionTrait>(
    db: &C,
    links: &[(String, String)],
) -> Result<Vec<Change>, ChangeError> {
    use fgbudget_actual_orm::transaction::{Column, Entity};
    for (transaction, schedule) in links {
        ensure_id(transaction)?;
        ensure_id(schedule)?;
    }
    if links.is_empty() {
        return Ok(Vec::new());
    }
    let ids = links.iter().map(|(transaction, _)| transaction.as_str());
    let live = Entity::find()
        .filter(Column::Id.is_in(ids))
        .filter(Column::Tombstone.eq(0))
        .all(db)
        .await?;
    let linked = links.iter().filter_map(|(transaction, schedule)| {
        live.iter().find(|row| row.id == *transaction)?;
        let columns = vec![("schedule", text(schedule.as_str()))];
        Some(update("transactions", transaction, columns))
    });
    Ok(linked.collect())
}

/// Takes every live transaction off the given schedules after one read, for items a person
/// takes back.
pub async fn unlink_schedules<C: ConnectionTrait>(
    db: &C,
    schedule_ids: &[String],
) -> Result<Vec<Change>, ChangeError> {
    use fgbudget_actual_orm::transaction::{Column, Entity};
    schedule_ids.iter().try_for_each(|id| ensure_id(id))?;
    if schedule_ids.is_empty() {
        return Ok(Vec::new());
    }
    let linked = Entity::find()
        .filter(Column::Schedule.is_in(schedule_ids.iter().map(String::as_str)))
        .filter(Column::Tombstone.eq(0))
        .all(db)
        .await?;
    let unlinked = linked.iter().map(|row| {
        let columns = vec![("schedule", Value::Null)];
        update("transactions", &row.id, columns)
    });
    Ok(unlinked.collect())
}
