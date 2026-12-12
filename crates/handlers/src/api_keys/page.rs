use fgbudget_auth::Actor;
use fgbudget_orm::DbConnection;
use fgbudget_queries::filtered_api_keys;
use fgbudget_wire::{ApiKeyData, ApiKeyPageQuery};
use fgbudget_wire_meta::{ApiError, Cursor, CursorPage, PageLimits, ResponseData};

use super::data::api_key_data;
use crate::paging::Paging;

/// One page of the caller's own keys by cursor, newest first, revoked ones included.
pub async fn handle(
    db: &DbConnection,
    actor: &Actor,
    pages: &PageLimits,
    query: ApiKeyPageQuery,
) -> Result<ResponseData<CursorPage<ApiKeyData>>, ApiError> {
    let paging = Paging::of(pages, query.size, query.after.as_deref())?;
    let after = paging.after.as_ref().map(Cursor::id_number::<i64>);
    let keys = filtered_api_keys(
        db,
        &actor.user_id,
        after.transpose()?,
        paging.size,
        query.active,
    )
    .await?;
    Ok(ResponseData::from_data(CursorPage::cut(
        keys,
        paging.size,
        |key| Cursor::of_id(key.id),
        api_key_data,
    )))
}
