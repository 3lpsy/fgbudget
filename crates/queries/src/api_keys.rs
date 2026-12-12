use chrono::{DateTime, Utc};
use fgbudget_orm::{DbConnection, api_key, begin_write, user};
use fgbudget_wire_meta::Pagination;
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, ConnectionTrait, EntityTrait, PaginatorTrait,
    QueryFilter, QueryOrder, sea_query::Expr,
};
use validator::Validate;

use crate::QueryError;
use crate::validate::{ensure, is_hash, is_id, is_label, is_token};

/// The most usable keys one user keeps at once. A person mints a handful.
pub const MAX_API_KEYS_PER_USER: u64 = 64;
const MAX_KEY_NAME_CHARS: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewApiKey {
    pub user_id: String,
    pub name: String,
    /// The SHA-256 of the key in lowercase hex. The key itself never comes this far.
    pub key_hash: String,
    pub prefix: String,
    pub read_only: bool,
}

/// Stores a key. `None` when the user already keeps `MAX_API_KEYS_PER_USER` usable ones: the
/// count and the insert share one transaction, so two mints cannot both take the last place.
pub async fn insert_api_key(
    db: &DbConnection,
    key: NewApiKey,
    now: DateTime<Utc>,
) -> Result<Option<api_key::Model>, QueryError> {
    ensure(is_id(&key.user_id), "user id is malformed")?;
    ensure(
        is_label(&key.name, MAX_KEY_NAME_CHARS),
        "key name must be 1..64 characters without control characters",
    )?;
    ensure(is_hash(&key.key_hash), "key hash must be 64 hex characters")?;
    ensure(
        is_token(&key.prefix, 32),
        "key prefix must be 1..32 printable ASCII characters",
    )?;
    let txn = begin_write(db).await?;
    let usable = api_key::Entity::find()
        .filter(api_key::Column::UserId.eq(key.user_id.as_str()))
        .filter(api_key::Column::RevokedAt.is_null())
        .count(&txn)
        .await?;
    if usable >= MAX_API_KEYS_PER_USER {
        return Ok(None);
    }
    let row = api_key::ActiveModel {
        user_id: Set(key.user_id),
        name: Set(key.name.trim().to_owned()),
        key_hash: Set(key.key_hash),
        prefix: Set(key.prefix),
        read_only: Set(key.read_only),
        created_at: Set(now),
        last_used_at: Set(None),
        revoked_at: Set(None),
        ..Default::default()
    };
    let stored = row.insert(&txn).await?;
    txn.commit().await?;
    Ok(Some(stored))
}

/// The key with this hash and the user it acts as, revoked or not and whatever the user's
/// state: the caller decides what each is told.
pub async fn find_api_key_by_hash<C: ConnectionTrait>(
    db: &C,
    key_hash: &str,
) -> Result<Option<(api_key::Model, user::Model)>, QueryError> {
    if !is_hash(key_hash) {
        return Ok(None);
    }
    let found = api_key::Entity::find()
        .filter(api_key::Column::KeyHash.eq(key_hash))
        .find_also_related(user::Entity)
        .one(db)
        .await?;
    Ok(found.and_then(|(key, user)| Some((key, user?))))
}

/// One page of a user's keys, newest first and revoked ones included, with their count.
pub async fn list_api_keys<C: ConnectionTrait>(
    db: &C,
    user_id: &str,
    pagination: &Pagination,
) -> Result<(Vec<api_key::Model>, u64), QueryError> {
    pagination
        .validate()
        .map_err(|_| QueryError::Invalid("pagination is out of range"))?;
    let pages = api_key::Entity::find()
        .filter(api_key::Column::UserId.eq(user_id))
        .order_by_desc(api_key::Column::Id)
        .paginate(db, u64::from(pagination.size));
    let total = pages.num_items().await?;
    let keys = pages.fetch_page(u64::from(pagination.page)).await?;
    Ok((keys, total))
}

/// Revokes a user's own usable key and says whether there was one. Nothing caches keys, so the
/// next request with it is refused.
pub async fn revoke_api_key<C: ConnectionTrait>(
    db: &C,
    user_id: &str,
    id: i64,
    now: DateTime<Utc>,
) -> Result<bool, QueryError> {
    ensure(id > 0, "key id must be positive")?;
    let revoked = api_key::Entity::update_many()
        .col_expr(api_key::Column::RevokedAt, Expr::value(now))
        .filter(api_key::Column::Id.eq(id))
        .filter(api_key::Column::UserId.eq(user_id))
        .filter(api_key::Column::RevokedAt.is_null())
        .exec(db)
        .await?;
    Ok(revoked.rows_affected == 1)
}

/// Records that a key was used. A key deleted meanwhile is left deleted.
pub async fn touch_api_key<C: ConnectionTrait>(
    db: &C,
    id: i64,
    at: DateTime<Utc>,
) -> Result<(), QueryError> {
    api_key::Entity::update_many()
        .col_expr(api_key::Column::LastUsedAt, Expr::value(at))
        .filter(api_key::Column::Id.eq(id))
        .exec(db)
        .await?;
    Ok(())
}
