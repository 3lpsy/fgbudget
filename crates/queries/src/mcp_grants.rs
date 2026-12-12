use chrono::{DateTime, Duration, Utc};
use fgbudget_orm::{DbConnection, begin_write, mcp_credential, mcp_grant};
use sea_orm::sea_query::Expr;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, PaginatorTrait, QueryFilter,
    QueryOrder, QuerySelect,
};

use crate::QueryError;
use crate::validate::{ensure, is_hash, is_id, is_label, is_token};

pub async fn issue_mcp_grant(
    db: &DbConnection,
    grant: mcp_grant::Model,
    code: mcp_credential::Model,
) -> Result<(), QueryError> {
    let txn = begin_write(db).await?;
    ensure(
        is_id(&grant.id)
            && is_id(&grant.user_id)
            && is_label(&grant.subject, 255)
            && is_token(&grant.client_id, 255)
            && is_token(&grant.redirect_uri, 2048)
            && is_token(&grant.resource, 2048)
            && is_token(&grant.challenge, 43)
            && grant.challenge.len() == 43
            && is_label(&grant.scope, 1024)
            && grant.revoked_at.is_none()
            && grant.expires_at > grant.created_at
            && grant.expires_at <= grant.created_at + Duration::days(90),
        "invalid MCP grant",
    )?;
    ensure(
        code.kind == "code" && code.grant_id == grant.id && code.expires_at <= grant.expires_at,
        "invalid MCP authorization code",
    )?;
    // Expired grants can no longer revoke or refresh anything. Their credentials cascade.
    mcp_grant::Entity::delete_many()
        .filter(mcp_grant::Column::ExpiresAt.lte(grant.created_at))
        .exec(&txn)
        .await?;
    let count = mcp_grant::Entity::find()
        .filter(mcp_grant::Column::UserId.eq(grant.user_id.as_str()))
        .filter(mcp_grant::Column::RevokedAt.is_null())
        .count(&txn)
        .await?;
    ensure(count < 128, "too many active MCP grants")?;
    mcp_grant::ActiveModel::from(grant).insert(&txn).await?;
    insert_secret(&txn, code).await?;
    txn.commit().await?;
    Ok(())
}

async fn insert_secret<C: ConnectionTrait>(
    db: &C,
    value: mcp_credential::Model,
) -> Result<(), QueryError> {
    ensure(
        is_hash(&value.hash)
            && is_id(&value.grant_id)
            && !value.spent
            && matches!(value.kind.as_str(), "code" | "access" | "refresh")
            && !value.sealed.is_empty()
            && value.sealed.len() <= 65536,
        "invalid MCP credential",
    )?;
    mcp_credential::ActiveModel::from(value).insert(db).await?;
    Ok(())
}

pub async fn find_mcp_credential<C: ConnectionTrait>(
    db: &C,
    hash: &str,
) -> Result<Option<(mcp_credential::Model, mcp_grant::Model)>, QueryError> {
    if !is_hash(hash) {
        return Ok(None);
    }
    let row = mcp_credential::Entity::find_by_id(hash)
        .find_also_related(mcp_grant::Entity)
        .one(db)
        .await?;
    Ok(row.and_then(|(token, grant)| Some((token, grant?))))
}

/// Claim a code or refresh token before contacting the issuer. Concurrent reuse revokes its grant.
pub async fn claim_mcp_credential(
    db: &DbConnection,
    hash: &str,
    now: DateTime<Utc>,
) -> Result<bool, QueryError> {
    let txn = begin_write(db).await?;
    let Some((current, grant)) = find_mcp_credential(&txn, hash).await? else {
        return Ok(false);
    };
    if !matches!(current.kind.as_str(), "code" | "refresh")
        || grant.revoked_at.is_some()
        || grant.expires_at <= now
        || current.expires_at <= now
    {
        return Ok(false);
    }
    if current.spent {
        revoke_mcp_grant(&txn, &grant.user_id, &grant.id, now).await?;
        txn.commit().await?;
        return Ok(false);
    }
    mcp_credential::Entity::update_many()
        .col_expr(mcp_credential::Column::Spent, Expr::value(true))
        .col_expr(mcp_credential::Column::Sealed, Expr::value(""))
        .filter(mcp_credential::Column::Hash.eq(current.hash.as_str()))
        .exec(&txn)
        .await?;
    txn.commit().await?;
    Ok(true)
}

pub async fn rotate_mcp_credentials(
    db: &DbConnection,
    presented: &mcp_credential::Model,
    access: mcp_credential::Model,
    refresh: Option<mcp_credential::Model>,
    now: DateTime<Utc>,
) -> Result<bool, QueryError> {
    ensure(
        is_hash(&presented.hash)
            && matches!(presented.kind.as_str(), "code" | "refresh")
            && access.kind == "access"
            && access.grant_id == presented.grant_id
            && refresh
                .as_ref()
                .is_none_or(|r| r.kind == "refresh" && r.grant_id == presented.grant_id),
        "invalid MCP exchange",
    )?;
    let txn = begin_write(db).await?;
    let Some((current, grant)) = find_mcp_credential(&txn, &presented.hash).await? else {
        return Ok(false);
    };
    if grant.revoked_at.is_some() || grant.expires_at <= now || current.expires_at <= now {
        return Ok(false);
    }
    if !current.spent {
        return Ok(false);
    }
    ensure(
        access.expires_at <= grant.expires_at
            && refresh
                .as_ref()
                .is_none_or(|r| r.expires_at <= grant.expires_at),
        "token exceeds MCP consent lifetime",
    )?;
    insert_secret(&txn, access).await?;
    if let Some(value) = refresh {
        insert_secret(&txn, value).await?;
    }
    txn.commit().await?;
    Ok(true)
}

pub async fn active_mcp_grants<C: ConnectionTrait>(
    db: &C,
    user_id: &str,
    now: DateTime<Utc>,
) -> Result<Vec<mcp_grant::Model>, QueryError> {
    ensure(is_id(user_id), "invalid user id")?;
    Ok(mcp_grant::Entity::find()
        .filter(mcp_grant::Column::UserId.eq(user_id))
        .filter(mcp_grant::Column::ExpiresAt.gt(now))
        .filter(mcp_grant::Column::RevokedAt.is_null())
        .order_by_desc(mcp_grant::Column::CreatedAt)
        .limit(128)
        .all(db)
        .await?)
}

pub async fn revoke_mcp_grant<C: ConnectionTrait>(
    db: &C,
    user_id: &str,
    id: &str,
    now: DateTime<Utc>,
) -> Result<bool, QueryError> {
    ensure(is_id(user_id) && is_id(id), "invalid MCP grant id")?;
    let result = mcp_grant::Entity::update_many()
        .col_expr(mcp_grant::Column::RevokedAt, Expr::value(now))
        .filter(mcp_grant::Column::Id.eq(id))
        .filter(mcp_grant::Column::UserId.eq(user_id))
        .filter(mcp_grant::Column::RevokedAt.is_null())
        .exec(db)
        .await?;
    Ok(result.rows_affected == 1)
}
