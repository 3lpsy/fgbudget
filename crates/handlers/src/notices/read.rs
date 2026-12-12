use chrono::Utc;
use fgbudget_auth::Actor;
use fgbudget_orm::DbConnection;
use fgbudget_queries::mark_notice_read;
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::scope_of;

/// Marks a notice read, for everyone who sees it. One the actor may not see is not found.
pub async fn handle(
    db: &DbConnection,
    actor: &Actor,
    id: i64,
) -> Result<ResponseData<()>, ApiError> {
    let scope = scope_of(db, actor).await?;
    if !mark_notice_read(db, &scope, id, Utc::now()).await? {
        return Err(ApiError::not_found("Notice not found"));
    }
    Ok(ResponseData::from_data(()))
}
