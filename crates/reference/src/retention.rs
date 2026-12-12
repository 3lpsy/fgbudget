use chrono::{DateTime, Days, NaiveDate, Utc};
use fgbudget_orm::DbConnection;
use fgbudget_orm::reference_document::{Column, Entity};
use sea_orm::{ColumnTrait, Condition, EntityTrait, QueryFilter};

use crate::{Lifespan, ReferenceError};

/// Deletes the documents, of every budget, that stopped being used more than
/// `retention_days` ago: a passed `until` day, or a one-job document done that long. Their
/// jobs go with them. Returns how many documents went.
pub async fn prune_documents(
    db: &DbConnection,
    today: NaiveDate,
    now: DateTime<Utc>,
    retention_days: u32,
) -> Result<u64, ReferenceError> {
    let days = Days::new(u64::from(retention_days));
    let (Some(day), Some(moment)) = (today.checked_sub_days(days), now.checked_sub_days(days))
    else {
        return Ok(0);
    };
    let stale = Condition::all()
        .add(Column::Lifespan.eq(Lifespan::Until(day).kind()))
        .add(Column::KeepUntil.lt(day.to_string()));
    let done = Condition::all()
        .add(Column::Lifespan.eq(Lifespan::Job.kind()))
        .add(Column::DoneAt.lt(moment));
    let gone = Entity::delete_many()
        .filter(Condition::any().add(stale).add(done))
        .exec(db)
        .await?;
    Ok(gone.rows_affected)
}
