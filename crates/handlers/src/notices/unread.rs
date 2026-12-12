use fgbudget_auth::Actor;
use fgbudget_orm::DbConnection;
use fgbudget_queries::count_unread_notices;
use fgbudget_wire::NoticeCountData;
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::scope_of;

/// How many notices the actor may see and nobody has read: the number on the badge.
pub async fn handle(
    db: &DbConnection,
    actor: &Actor,
) -> Result<ResponseData<NoticeCountData>, ApiError> {
    let scope = scope_of(db, actor).await?;
    let unread = count_unread_notices(db, &scope).await?;
    Ok(ResponseData::from_data(NoticeCountData { unread }))
}
