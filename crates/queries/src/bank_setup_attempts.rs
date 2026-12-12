use chrono::{DateTime, Utc};
use fgbudget_orm::bank_setup_attempt::{self, Entity};
use sea_orm::{ActiveModelTrait, ActiveValue::Set, ConnectionTrait, EntityTrait};

use crate::QueryError;
use crate::validate::{ensure, is_hash, is_id};

/// Whether a setup token with this hash was sent to the bridge before.
pub async fn is_setup_token_tried<C: ConnectionTrait>(
    db: &C,
    token_hash: &str,
) -> Result<bool, QueryError> {
    ensure(is_hash(token_hash), "token hash is malformed")?;
    Ok(Entity::find_by_id(token_hash).one(db).await?.is_some())
}

/// Remembers that a setup token was sent to the bridge. The first record of a hash stays.
pub async fn record_setup_attempt<C: ConnectionTrait>(
    db: &C,
    token_hash: &str,
    file_id: &str,
    is_claimed: bool,
    now: DateTime<Utc>,
) -> Result<(), QueryError> {
    ensure(is_hash(token_hash), "token hash is malformed")?;
    ensure(is_id(file_id), "file id is malformed")?;
    let row = bank_setup_attempt::ActiveModel {
        token_hash: Set(token_hash.to_owned()),
        file_id: Set(file_id.to_owned()),
        claimed: Set(is_claimed),
        created_at: Set(now),
    };
    if Entity::find_by_id(token_hash).one(db).await?.is_none() {
        row.insert(db).await?;
    }
    Ok(())
}
