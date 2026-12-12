use chrono::Utc;
use fgbudget_orm::user::{self, Role};
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, ConnectionTrait, EntityTrait, PaginatorTrait,
    QueryFilter, QueryOrder, sea_query::Expr,
};

use crate::validate::{MAX_IDS, MAX_NAME_CHARS, ensure, is_id, is_label};
use crate::{QueryError, new_uuid};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewUser {
    /// The identity the OpenID provider reports for this person.
    pub user_name: String,
    pub display_name: Option<String>,
    pub role: Role,
    pub enabled: bool,
    pub is_owner: bool,
}

pub(crate) fn ensure_user_name(name: &str) -> Result<(), QueryError> {
    ensure(
        is_label(name, MAX_NAME_CHARS),
        "user name must be 1..255 characters without control characters",
    )
}

/// A display name as stored: trimmed, and absent when blank.
pub(crate) fn display_name(name: Option<String>) -> Result<Option<String>, QueryError> {
    let name = name.map(|name| name.trim().to_owned());
    let Some(name) = name.filter(|name| !name.is_empty()) else {
        return Ok(None);
    };
    ensure(
        is_label(&name, MAX_NAME_CHARS),
        "display name must be at most 255 characters without control characters",
    )?;
    Ok(Some(name))
}

/// Stores a user under a new id. `QueryError::Exists` when the name is taken.
pub async fn insert_user<C: ConnectionTrait>(
    db: &C,
    new: NewUser,
) -> Result<user::Model, QueryError> {
    ensure_user_name(&new.user_name)?;
    let row = user::ActiveModel {
        id: Set(new_uuid()?),
        user_name: Set(new.user_name),
        display_name: Set(display_name(new.display_name)?),
        role: Set(new.role),
        enabled: Set(new.enabled),
        is_owner: Set(new.is_owner),
        created_at: Set(Utc::now()),
    };
    Ok(row.insert(db).await?)
}

pub async fn find_user<C: ConnectionTrait>(
    db: &C,
    id: &str,
) -> Result<Option<user::Model>, QueryError> {
    if !is_id(id) {
        return Ok(None);
    }
    Ok(user::Entity::find_by_id(id).one(db).await?)
}

/// The users with these ids, in no order; a malformed or unknown id names nobody. For names
/// shown beside what someone did, member or not.
pub async fn find_users<C: ConnectionTrait>(
    db: &C,
    ids: &[&str],
) -> Result<Vec<user::Model>, QueryError> {
    ensure(ids.len() <= MAX_IDS, "at most 1000 users at a time")?;
    let ids: Vec<&str> = ids.iter().copied().filter(|id| is_id(id)).collect();
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(user::Entity::find()
        .filter(user::Column::Id.is_in(ids))
        .all(db)
        .await?)
}

pub async fn find_user_by_name<C: ConnectionTrait>(
    db: &C,
    user_name: &str,
) -> Result<Option<user::Model>, QueryError> {
    if !is_label(user_name, MAX_NAME_CHARS) {
        return Ok(None);
    }
    Ok(user::Entity::find()
        .filter(user::Column::UserName.eq(user_name))
        .one(db)
        .await?)
}

/// The server owner: the first account ever signed in.
pub async fn find_owner<C: ConnectionTrait>(db: &C) -> Result<Option<user::Model>, QueryError> {
    Ok(user::Entity::find()
        .filter(user::Column::IsOwner.eq(true))
        .one(db)
        .await?)
}

pub async fn count_users<C: ConnectionTrait>(db: &C) -> Result<u64, QueryError> {
    Ok(user::Entity::find().count(db).await?)
}

/// Every user, oldest first, so the owner leads.
pub async fn list_users<C: ConnectionTrait>(db: &C) -> Result<Vec<user::Model>, QueryError> {
    Ok(user::Entity::find()
        .order_by_asc(user::Column::CreatedAt)
        .order_by_asc(user::Column::Id)
        .all(db)
        .await?)
}

/// Stores the name the provider reports for a user who had none.
pub async fn set_display_name<C: ConnectionTrait>(
    db: &C,
    id: &str,
    name: &str,
) -> Result<(), QueryError> {
    let Some(name) = display_name(Some(name.to_owned()))? else {
        return Ok(());
    };
    user::Entity::update_many()
        .col_expr(user::Column::DisplayName, Expr::value(name))
        .filter(user::Column::Id.eq(id))
        .exec(db)
        .await?;
    Ok(())
}
