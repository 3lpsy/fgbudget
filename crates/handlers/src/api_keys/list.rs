use fgbudget_auth::Actor;
use fgbudget_orm::DbConnection;
use fgbudget_queries::list_api_keys;
use fgbudget_wire::ApiKeyData;
use fgbudget_wire_meta::{ApiError, Pagination, Paginator, ResponseData};

use super::data::api_key_data;

/// One page of the caller's own keys, newest first, revoked ones included.
pub async fn handle(
    db: &DbConnection,
    actor: &Actor,
    pagination: Pagination,
) -> Result<ResponseData<Vec<ApiKeyData>>, ApiError> {
    let (keys, total) = list_api_keys(db, &actor.user_id, &pagination).await?;
    let data = keys.into_iter().map(api_key_data).collect();
    Ok(ResponseData::from_page(
        data,
        Paginator::new(&pagination, total),
    ))
}
