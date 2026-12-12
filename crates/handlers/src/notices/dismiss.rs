use chrono::Utc;
use fgbudget_auth::Actor;
use fgbudget_orm::DbConnection;
use fgbudget_queries::dismiss_notice;
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::scope_of;

/// Takes a notice out of the feed, for everyone who sees it. If its failure happens again a
/// new notice says so. One the actor may not see is not found.
pub async fn handle(
    db: &DbConnection,
    actor: &Actor,
    id: i64,
) -> Result<ResponseData<()>, ApiError> {
    let scope = scope_of(db, actor).await?;
    if !dismiss_notice(db, &scope, id, Utc::now()).await? {
        return Err(ApiError::not_found("Notice not found"));
    }
    tracing::info!(notice_id = id, "notice dismissed");
    Ok(ResponseData::from_data(()))
}
