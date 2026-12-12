use fgbudget_actual_orm::schedule_next_date;
use fgbudget_sync_core::Change;
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter};

use super::row::{NEXT, live_schedule, next_value};
use crate::base::{ChangeError, Now, ensure_id, int, update};

/// Upstream's `setNextDate`. `is_reset` moves the base date too, as an edit of the date does;
/// an advance past a paid occurrence moves only the local one and keeps the base's stamp.
pub async fn set_schedule_next_date<C: ConnectionTrait>(
    db: &C,
    id: &str,
    next: Option<i64>,
    is_reset: bool,
    now: Now,
) -> Result<Vec<Change>, ChangeError> {
    live_schedule(db, id).await?;
    let row = schedule_next_date::Entity::find()
        .filter(schedule_next_date::Column::ScheduleId.eq(id))
        .filter(schedule_next_date::Column::Tombstone.eq(0))
        .one(db)
        .await?
        .ok_or(ChangeError::NotFound("schedule"))?;
    Ok(vec![next_date_change(&row, next, is_reset, now)])
}

fn next_date_change(
    row: &schedule_next_date::Model,
    next: Option<i64>,
    is_reset: bool,
    now: Now,
) -> Change {
    let stamp = int(now.millis as i64);
    let columns = if is_reset {
        vec![
            ("local_next_date", next_value(next)),
            ("local_next_date_ts", stamp.clone()),
            ("base_next_date", next_value(next)),
            ("base_next_date_ts", stamp),
        ]
    } else {
        let base = row.base_next_date_ts.map_or(stamp, int);
        vec![
            ("local_next_date", next_value(next)),
            ("local_next_date_ts", base),
        ]
    };
    update(NEXT, &row.id, columns)
}

/// Upstream's advance past a paid occurrence for many schedules after one read: the local
/// date moves and keeps the base's stamp. A schedule with no next-date row is passed over.
pub async fn advance_schedules<C: ConnectionTrait>(
    db: &C,
    moves: &[(String, i64)],
    now: Now,
) -> Result<Vec<Change>, ChangeError> {
    moves.iter().try_for_each(|(id, _)| ensure_id(id))?;
    if moves.is_empty() {
        return Ok(Vec::new());
    }
    let rows = schedule_next_date::Entity::find()
        .filter(
            schedule_next_date::Column::ScheduleId.is_in(moves.iter().map(|(id, _)| id.as_str())),
        )
        .filter(schedule_next_date::Column::Tombstone.eq(0))
        .all(db)
        .await?;
    let changes = moves.iter().filter_map(|(id, next)| {
        let row = rows
            .iter()
            .find(|row| row.schedule_id.as_deref() == Some(id.as_str()))?;
        Some(next_date_change(row, Some(*next), false, now))
    });
    Ok(changes.collect())
}
