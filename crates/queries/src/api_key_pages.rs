use fgbudget_orm::api_key;
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder, QuerySelect};

use crate::QueryError;
use crate::validate::ensure_page_limit;

/// One page of a user's keys, newest first and revoked ones included, read one past `limit`
/// so the caller knows whether more follow. `after` is the id of the last key of the page
/// before; ids rise with time, so the id is both the order and its own tiebreak.
pub async fn page_api_keys<C: ConnectionTrait>(
    db: &C,
    user_id: &str,
    after: Option<i64>,
    limit: u32,
) -> Result<Vec<api_key::Model>, QueryError> {
    filtered_api_keys(db, user_id, after, limit, false).await
}

pub async fn filtered_api_keys<C: ConnectionTrait>(
    db: &C,
    user_id: &str,
    after: Option<i64>,
    limit: u32,
    active: bool,
) -> Result<Vec<api_key::Model>, QueryError> {
    ensure_page_limit(limit)?;
    let mut own = api_key::Entity::find().filter(api_key::Column::UserId.eq(user_id));
    if active {
        own = own.filter(api_key::Column::RevokedAt.is_null());
    }
    if let Some(after) = after {
        own = own.filter(api_key::Column::Id.lt(after));
    }
    Ok(own
        .order_by_desc(api_key::Column::Id)
        .limit(u64::from(limit) + 1)
        .all(db)
        .await?)
}
