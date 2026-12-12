use super::row::{TABLE, live_schedule};
use crate::base::{ChangeError, ensure_id, tombstone};
use fgbudget_actual_orm::{rule, schedule};
use fgbudget_sync_core::Change;
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QuerySelect};
use std::collections::HashSet;

/// Upstream's `deleteSchedule`: the rule goes with the schedule.
pub async fn delete_schedule<C: ConnectionTrait>(
    db: &C,
    id: &str,
) -> Result<Vec<Change>, ChangeError> {
    let row = live_schedule(db, id).await?;
    deletions(db, vec![row]).await
}

/// `delete_schedule` for many schedules after one read; ids that name no live schedule are
/// passed over.
pub async fn delete_schedules<C: ConnectionTrait>(
    db: &C,
    ids: &[String],
) -> Result<Vec<Change>, ChangeError> {
    ids.iter().try_for_each(|id| ensure_id(id))?;
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let rows = schedule::Entity::find()
        .filter(schedule::Column::Id.is_in(ids.iter().map(String::as_str)))
        .filter(schedule::Column::Tombstone.eq(0))
        .all(db)
        .await?;
    deletions(db, rows).await
}

async fn deletions<C: ConnectionTrait>(
    db: &C,
    rows: Vec<schedule::Model>,
) -> Result<Vec<Change>, ChangeError> {
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let removed: HashSet<_> = rows.iter().map(|s| s.id.as_str()).collect();
    let owners: HashSet<_> = rows.iter().filter_map(|s| s.rule.as_deref()).collect();
    let active: Vec<(String, Option<String>)> = rule::Entity::find()
        .select_only()
        .columns([rule::Column::Id, rule::Column::Actions])
        .filter(rule::Column::Tombstone.eq(0))
        .into_tuple()
        .all(db)
        .await?;
    for (id, raw) in active {
        if owners.contains(id.as_str()) {
            continue;
        }
        let Some(actions) =
            raw.and_then(|raw| serde_json::from_str::<Vec<serde_json::Value>>(&raw).ok())
        else {
            continue;
        };
        if actions.iter().any(|a| {
            a["op"] == "link-schedule" && a["value"].as_str().is_some_and(|id| removed.contains(id))
        }) {
            return Err(ChangeError::Refused(
                "Remove or change the link in other rules before deleting this recurring item",
            ));
        }
    }
    let mut changes = Vec::new();
    for row in rows {
        if let Some(rule) = &row.rule {
            changes.push(tombstone("rules", rule));
        }
        changes.push(tombstone(TABLE, &row.id));
    }
    Ok(changes)
}
