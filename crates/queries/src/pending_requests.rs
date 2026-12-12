use chrono::{DateTime, Utc};
use fgbudget_orm::{DbConnection, begin_write, pending_openid_request as pending};
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, EntityTrait, PaginatorTrait, QueryFilter,
    QueryOrder,
};

use crate::QueryError;
use crate::validate::{ensure, is_token};

/// Sign-ins under way at once. At the cap the one closest to its end makes room, so a new
/// attempt always starts and nobody can hold the door shut.
pub const MAX_PENDING_REQUESTS: u64 = 1024;
const MAX_SECRET_BYTES: usize = 64;
const MAX_RETURN_URL_BYTES: usize = 2048;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewPendingRequest {
    pub state: String,
    pub code_verifier: String,
    pub return_url: String,
    pub expires_at: DateTime<Utc>,
}

/// Stores a sign-in that is leaving for the provider, after sweeping the ones past their end.
pub async fn insert_pending_request(
    db: &DbConnection,
    new: NewPendingRequest,
    now: DateTime<Utc>,
) -> Result<(), QueryError> {
    ensure(is_token(&new.state, MAX_SECRET_BYTES), "state is malformed")?;
    ensure(
        is_token(&new.code_verifier, MAX_SECRET_BYTES),
        "code verifier is malformed",
    )?;
    ensure(
        is_token(&new.return_url, MAX_RETURN_URL_BYTES),
        "return URL is malformed",
    )?;
    let txn = begin_write(db).await?;
    pending::Entity::delete_many()
        .filter(pending::Column::ExpiresAt.lte(now))
        .exec(&txn)
        .await?;
    if pending::Entity::find().count(&txn).await? >= MAX_PENDING_REQUESTS {
        let oldest = pending::Entity::find()
            .order_by_asc(pending::Column::ExpiresAt)
            .one(&txn)
            .await?;
        if let Some(oldest) = oldest {
            pending::Entity::delete_by_id(oldest.state)
                .exec(&txn)
                .await?;
        }
    }
    let row = pending::ActiveModel {
        state: Set(new.state),
        code_verifier: Set(new.code_verifier),
        return_url: Set(new.return_url),
        expires_at: Set(new.expires_at),
    };
    row.insert(&txn).await?;
    txn.commit().await?;
    Ok(())
}

/// The sign-in of `state`, once: it is deleted as it is read, so a second answer for the same
/// attempt finds nothing. One past its end is deleted and not returned.
pub async fn take_pending_request(
    db: &DbConnection,
    state: &str,
    now: DateTime<Utc>,
) -> Result<Option<pending::Model>, QueryError> {
    if !is_token(state, MAX_SECRET_BYTES) {
        return Ok(None);
    }
    let txn = begin_write(db).await?;
    let Some(found) = pending::Entity::find_by_id(state).one(&txn).await? else {
        return Ok(None);
    };
    pending::Entity::delete_by_id(state).exec(&txn).await?;
    txn.commit().await?;
    Ok(Some(found).filter(|request| request.expires_at > now))
}
