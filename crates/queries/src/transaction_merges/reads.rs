use chrono::{DateTime, Utc};
use fgbudget_orm::transaction_merge::{self, Column, Entity, Kind, STATE_MERGED};
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder, QuerySelect};

use super::record::ensure_ref;
use crate::QueryError;
use crate::validate::{ensure, is_id};

/// The most merge records one read returns. A household merges a few transactions a week.
pub const MAX_LISTED_MERGES: u64 = 5000;

/// A file's standing merges, newest first: every one not split apart.
pub async fn list_standing_merges<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
) -> Result<Vec<transaction_merge::Model>, QueryError> {
    ensure(is_id(file_id), "file id is malformed")?;
    Ok(Entity::find()
        .filter(Column::FileId.eq(file_id))
        .filter(Column::State.eq(STATE_MERGED))
        .order_by_desc(Column::CreatedAt)
        .order_by_desc(Column::Id)
        .limit(MAX_LISTED_MERGES)
        .all(db)
        .await?)
}

/// The standing merges into one kept transaction, newest first.
pub async fn list_merges_into<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    kept_id: &str,
) -> Result<Vec<transaction_merge::Model>, QueryError> {
    ensure(is_id(file_id), "file id is malformed")?;
    ensure_ref(kept_id)?;
    Ok(Entity::find()
        .filter(Column::FileId.eq(file_id))
        .filter(Column::KeptId.eq(kept_id))
        .filter(Column::State.eq(STATE_MERGED))
        .order_by_desc(Column::CreatedAt)
        .order_by_desc(Column::Id)
        .all(db)
        .await?)
}

/// A file's merge records made before `older_than`, standing or split, oldest first: what
/// retention looks at. The caller deletes the ones whose rows are both gone from the budget.
pub async fn list_merges_before<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    older_than: DateTime<Utc>,
) -> Result<Vec<transaction_merge::Model>, QueryError> {
    ensure(is_id(file_id), "file id is malformed")?;
    Ok(Entity::find()
        .filter(Column::FileId.eq(file_id))
        .filter(Column::CreatedAt.lt(older_than))
        .order_by_asc(Column::CreatedAt)
        .limit(MAX_LISTED_MERGES)
        .all(db)
        .await?)
}

/// Deletes merge records by id and returns how many went.
pub async fn delete_merges<C: ConnectionTrait>(db: &C, ids: &[String]) -> Result<u64, QueryError> {
    if ids.is_empty() {
        return Ok(0);
    }
    let gone = Entity::delete_many()
        .filter(Column::Id.is_in(ids.iter().map(String::as_str)))
        .exec(db)
        .await?;
    Ok(gone.rows_affected)
}

/// One standing merge without its snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StandingMerge {
    pub kept_id: String,
    pub absorbed_id: String,
    pub kind: Kind,
    pub created_at: DateTime<Utc>,
}

/// A file's standing merges without their snapshots: what a listing marks and what a sync
/// guards. A kind this server does not know reads as a merge.
pub async fn standing_merges<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
) -> Result<Vec<StandingMerge>, QueryError> {
    ensure(is_id(file_id), "file id is malformed")?;
    let rows: Vec<(String, String, String, DateTime<Utc>)> = Entity::find()
        .select_only()
        .column(Column::KeptId)
        .column(Column::AbsorbedId)
        .column(Column::Kind)
        .column(Column::CreatedAt)
        .filter(Column::FileId.eq(file_id))
        .filter(Column::State.eq(STATE_MERGED))
        .limit(MAX_LISTED_MERGES)
        .into_tuple()
        .all(db)
        .await?;
    let standing = rows
        .into_iter()
        .map(|(kept_id, absorbed_id, kind, created_at)| StandingMerge {
            kept_id,
            absorbed_id,
            kind: Kind::parse(&kind).unwrap_or_default(),
            created_at,
        });
    Ok(standing.collect())
}
