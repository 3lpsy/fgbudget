use chrono::{DateTime, Utc};
use fgbudget_orm::notice;
use sea_orm::{
    ColumnTrait, Condition, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder, QuerySelect,
};

use crate::QueryError;
use crate::notices::{NoticeFilter, NoticeScope, shown_notices};
use crate::validate::ensure_page_limit;

/// One page of the feed, most recently seen first and then the higher id, read one past
/// `limit` so the caller knows whether more follow. `after` is the last notice of the page
/// before: when it was last seen and its id. No count is taken.
pub async fn page_notices<C: ConnectionTrait>(
    db: &C,
    scope: &NoticeScope,
    filter: &NoticeFilter,
    after: Option<(DateTime<Utc>, i64)>,
    limit: u32,
) -> Result<Vec<notice::Model>, QueryError> {
    ensure_page_limit(limit)?;
    let Some(mut shown) = shown_notices(scope, filter)? else {
        return Ok(Vec::new());
    };
    if let Some((seen, id)) = after {
        let same_moment = Condition::all()
            .add(notice::Column::LastSeenAt.eq(seen))
            .add(notice::Column::Id.lt(id));
        shown = shown.add(
            Condition::any()
                .add(notice::Column::LastSeenAt.lt(seen))
                .add(same_moment),
        );
    }
    Ok(notice::Entity::find()
        .filter(shown)
        .order_by_desc(notice::Column::LastSeenAt)
        .order_by_desc(notice::Column::Id)
        .limit(u64::from(limit) + 1)
        .all(db)
        .await?)
}
