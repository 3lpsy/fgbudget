use chrono::{DateTime, Utc};
use fgbudget_orm::session::{self, AuthMethod};
use fgbudget_orm::user;
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter,
};

use crate::QueryError;
use crate::validate::{ensure, is_hash, is_id};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSession {
    /// The SHA-256 of the token in lowercase hex. The token itself never comes this far.
    pub token_hash: String,
    pub user_id: String,
    /// `None`: the session never expires.
    pub expires_at: Option<DateTime<Utc>>,
    pub auth_method: AuthMethod,
}

pub async fn insert_session<C: ConnectionTrait>(
    db: &C,
    new: NewSession,
    now: DateTime<Utc>,
) -> Result<session::Model, QueryError> {
    ensure(
        is_hash(&new.token_hash),
        "token hash must be 64 hex characters",
    )?;
    ensure(is_id(&new.user_id), "user id is malformed")?;
    let row = session::ActiveModel {
        token_hash: Set(new.token_hash),
        user_id: Set(new.user_id),
        expires_at: Set(new.expires_at),
        auth_method: Set(new.auth_method),
        created_at: Set(now),
    };
    Ok(row.insert(db).await?)
}

/// The session with this hash and its user, when the user is enabled: a disabled user's token
/// looks like no token, as upstream answers it. Expiry is the caller's to judge.
pub async fn find_session<C: ConnectionTrait>(
    db: &C,
    token_hash: &str,
) -> Result<Option<(session::Model, user::Model)>, QueryError> {
    if !is_hash(token_hash) {
        return Ok(None);
    }
    let found = session::Entity::find_by_id(token_hash)
        .find_also_related(user::Entity)
        .filter(user::Column::Enabled.eq(true))
        .one(db)
        .await?;
    Ok(found.and_then(|(session, user)| Some((session, user?))))
}

/// Deletes the session with this hash and says whether there was one.
pub async fn delete_session<C: ConnectionTrait>(
    db: &C,
    token_hash: &str,
) -> Result<bool, QueryError> {
    if !is_hash(token_hash) {
        return Ok(false);
    }
    let deleted = session::Entity::delete_by_id(token_hash).exec(db).await?;
    Ok(deleted.rows_affected == 1)
}

pub async fn delete_sessions_of_user<C: ConnectionTrait>(
    db: &C,
    user_id: &str,
) -> Result<u64, QueryError> {
    let deleted = session::Entity::delete_many()
        .filter(session::Column::UserId.eq(user_id))
        .exec(db)
        .await?;
    Ok(deleted.rows_affected)
}

/// Deletes every session that expired before `cutoff` and returns how many.
pub async fn prune_sessions_expired_before<C: ConnectionTrait>(
    db: &C,
    cutoff: DateTime<Utc>,
) -> Result<u64, QueryError> {
    let deleted = session::Entity::delete_many()
        .filter(session::Column::ExpiresAt.lt(cutoff))
        .exec(db)
        .await?;
    Ok(deleted.rows_affected)
}
