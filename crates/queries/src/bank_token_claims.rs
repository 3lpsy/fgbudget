use chrono::{DateTime, Utc};
use fgbudget_orm::bank_token_claim::{self, Entity};
use sea_orm::{ActiveModelTrait, ActiveValue::Set, ConnectionTrait, EntityTrait};

use crate::QueryError;
use crate::validate::{ensure, is_hash, is_id};

/// The record of a setup token with this hash, for this budget file only: a token says
/// nothing about another file.
pub async fn find_token_claim<C: ConnectionTrait>(
    db: &C,
    token_hash: &str,
    file_id: &str,
) -> Result<Option<bank_token_claim::Model>, QueryError> {
    ensure(is_hash(token_hash), "token hash is malformed")?;
    ensure(is_id(file_id), "file id is malformed")?;
    let row = Entity::find_by_id(token_hash).one(db).await?;
    Ok(row.filter(|row| row.file_id == file_id))
}

/// Remembers the connection a claimed setup token was stored as; the first record of a hash
/// stays. Called in the transaction that stores the access, so neither is without the other.
pub async fn record_token_claim<C: ConnectionTrait>(
    db: &C,
    token_hash: &str,
    file_id: &str,
    connection_id: &str,
    now: DateTime<Utc>,
) -> Result<(), QueryError> {
    ensure(is_hash(token_hash), "token hash is malformed")?;
    ensure(is_id(file_id), "file id is malformed")?;
    ensure(is_id(connection_id), "connection id is malformed")?;
    if Entity::find_by_id(token_hash).one(db).await?.is_some() {
        return Ok(());
    }
    let row = bank_token_claim::ActiveModel {
        token_hash: Set(token_hash.to_owned()),
        file_id: Set(file_id.to_owned()),
        connection_id: Set(connection_id.to_owned()),
        created_at: Set(now),
    };
    row.insert(db).await?;
    Ok(())
}
