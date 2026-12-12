use fgbudget_actual_orm::schedule;
use sea_orm::{ConnectionTrait, EntityTrait};

use crate::base::{ChangeError, ensure_id, int};

pub(super) const TABLE: &str = "schedules";
pub(super) const NEXT: &str = "schedules_next_date";

pub(super) fn next_value(next: Option<i64>) -> fgbudget_sync_values::Value {
    next.map_or(fgbudget_sync_values::Value::Null, int)
}

pub(super) async fn live_schedule<C: ConnectionTrait>(
    db: &C,
    id: &str,
) -> Result<schedule::Model, ChangeError> {
    ensure_id(id)?;
    let row = schedule::Entity::find_by_id(id).one(db).await?;
    row.filter(|row| row.tombstone.unwrap_or(0) == 0)
        .ok_or(ChangeError::NotFound("schedule"))
}
