use std::collections::HashSet;

use chrono::Utc;
use fgbudget_orm::{file, file_access, user};
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, ConnectionTrait, EntityTrait, PaginatorTrait,
    QueryFilter, QueryOrder,
};

use crate::QueryError;
use crate::validate::{MAX_IDS, ensure, is_id};

/// Whether a user was given a file. The owner has no row and is not counted here.
pub async fn has_file_access<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    user_id: &str,
) -> Result<bool, QueryError> {
    if !is_id(file_id) || !is_id(user_id) {
        return Ok(false);
    }
    let rows = file_access::Entity::find_by_id((file_id.to_owned(), user_id.to_owned()))
        .count(db)
        .await?;
    Ok(rows > 0)
}

/// Gives a user a file. `QueryError::Exists` when they already have it.
pub async fn grant_file_access<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    user_id: &str,
) -> Result<(), QueryError> {
    ensure(is_id(file_id), "file id is malformed")?;
    ensure(is_id(user_id), "user id is malformed")?;
    let row = file_access::ActiveModel {
        file_id: Set(file_id.to_owned()),
        user_id: Set(user_id.to_owned()),
        created_at: Set(Utc::now()),
    };
    row.insert(db).await?;
    Ok(())
}

/// Takes a file back from the named users and returns how many had it.
pub async fn revoke_file_access<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    user_ids: &[String],
) -> Result<u64, QueryError> {
    ensure(user_ids.len() <= MAX_IDS, "too many ids")?;
    let ids: Vec<&str> = user_ids.iter().map(String::as_str).collect();
    let deleted = file_access::Entity::delete_many()
        .filter(file_access::Column::FileId.eq(file_id))
        .filter(file_access::Column::UserId.is_in(ids))
        .exec(db)
        .await?;
    Ok(deleted.rows_affected)
}

/// The users a file was given to, oldest account first.
pub async fn list_file_access<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
) -> Result<Vec<user::Model>, QueryError> {
    let rows = file_access::Entity::find()
        .filter(file_access::Column::FileId.eq(file_id))
        .find_also_related(user::Entity)
        .order_by_asc(user::Column::CreatedAt)
        .order_by_asc(user::Column::Id)
        .all(db)
        .await?;
    Ok(rows.into_iter().filter_map(|(_, user)| user).collect())
}

/// Every enabled user with whether the file was given to them: who a file could be shared with.
pub async fn list_access_candidates<C: ConnectionTrait>(
    db: &C,
    file: &file::Model,
) -> Result<Vec<(user::Model, bool)>, QueryError> {
    let granted: HashSet<String> = file_access::Entity::find()
        .filter(file_access::Column::FileId.eq(file.id.as_str()))
        .all(db)
        .await?
        .into_iter()
        .map(|row| row.user_id)
        .collect();
    let users = user::Entity::find()
        .filter(user::Column::Enabled.eq(true))
        .order_by_asc(user::Column::CreatedAt)
        .order_by_asc(user::Column::Id)
        .all(db)
        .await?;
    Ok(users
        .into_iter()
        .map(|user| {
            let has_access = granted.contains(&user.id);
            (user, has_access)
        })
        .collect())
}
