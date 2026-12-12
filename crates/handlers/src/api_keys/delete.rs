use chrono::Utc;
use fgbudget_auth::Actor;
use fgbudget_orm::DbConnection;
use fgbudget_queries::revoke_api_key;
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::ensure_signed_in;

/// Revokes one of the caller's own keys. Nothing caches keys, so the next request with it is
/// refused. Another user's key, or one already revoked, is not found.
pub async fn handle(
    db: &DbConnection,
    actor: &Actor,
    id: i64,
) -> Result<ResponseData<()>, ApiError> {
    ensure_signed_in(actor)?;
    if !revoke_api_key(db, &actor.user_id, id, Utc::now()).await? {
        return Err(ApiError::not_found("API key not found"));
    }
    tracing::info!(revoked_key_id = id, "api key revoked");
    Ok(ResponseData::from_data(()))
}
