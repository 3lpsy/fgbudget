use chrono::Utc;
use fgbudget_auth::Actor;
use fgbudget_orm::DbConnection;
use fgbudget_queries::{MAX_API_KEYS_PER_USER, NewApiKey, insert_api_key};
use fgbudget_wire::{ApiKeyCreatedData, ApiKeyStoreData};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{api_key_data, ensure_signed_in};

/// Mints a key that acts as the caller. The answer is the only time the key is shown.
pub async fn handle(
    db: &DbConnection,
    actor: &Actor,
    data: ApiKeyStoreData,
) -> Result<ResponseData<ApiKeyCreatedData>, ApiError> {
    ensure_signed_in(actor)?;
    let minted = fgbudget_api_keys::mint().map_err(|error| {
        tracing::error!(%error, "the system random generator failed");
        ApiError::panic("Internal server error")
    })?;
    let key = NewApiKey {
        user_id: actor.user_id.clone(),
        name: data.name,
        key_hash: minted.hash,
        prefix: minted.prefix,
        read_only: data.read_only,
    };
    let Some(stored) = insert_api_key(db, key, Utc::now()).await? else {
        return Err(ApiError::conflict(format!(
            "You already have {MAX_API_KEYS_PER_USER} keys. Revoke one first"
        )));
    };
    tracing::info!(
        minted_key_id = stored.id,
        minted_key_prefix = %stored.prefix,
        read_only = stored.read_only,
        "api key minted"
    );
    Ok(ResponseData::from_data(ApiKeyCreatedData {
        key: api_key_data(stored),
        secret: minted.secret,
    }))
}
