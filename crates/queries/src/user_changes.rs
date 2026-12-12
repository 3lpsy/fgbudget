use fgbudget_orm::user::{self, Role};
use fgbudget_orm::{DbConnection, begin_write, file, session};
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, EntityTrait, IntoActiveModel, QueryFilter,
    sea_query::Expr,
};

use crate::users::{display_name, ensure_user_name};
use crate::{QueryError, find_owner, find_user};

/// What an admin may change of a user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserEdit {
    pub id: String,
    pub user_name: String,
    pub display_name: Option<String>,
    pub role: Role,
    pub enabled: bool,
}

/// Applies an edit; `None` when there is no such user. Disabling a user ends their sessions in
/// the same transaction, so no request of theirs runs after it.
pub async fn update_user(
    db: &DbConnection,
    edit: UserEdit,
) -> Result<Option<user::Model>, QueryError> {
    ensure_user_name(&edit.user_name)?;
    let display_name = display_name(edit.display_name)?;
    let txn = begin_write(db).await?;
    let Some(found) = find_user(&txn, &edit.id).await? else {
        return Ok(None);
    };
    let mut row = found.into_active_model();
    row.user_name = Set(edit.user_name);
    row.display_name = Set(display_name);
    row.role = Set(edit.role);
    row.enabled = Set(edit.enabled);
    let stored = row.update(&txn).await?;
    if !stored.enabled {
        session::Entity::delete_many()
            .filter(session::Column::UserId.eq(stored.id.as_str()))
            .exec(&txn)
            .await?;
    }
    txn.commit().await?;
    Ok(Some(stored))
}

/// Deletes a user and says whether one was deleted. The owner is never deleted. The user's files
/// go to the owner first; their sessions, keys and access rows go with the row.
pub async fn delete_user(db: &DbConnection, id: &str) -> Result<bool, QueryError> {
    let txn = begin_write(db).await?;
    let (Some(target), Some(owner)) = (find_user(&txn, id).await?, find_owner(&txn).await?) else {
        return Ok(false);
    };
    if target.is_owner {
        return Ok(false);
    }
    file::Entity::update_many()
        .col_expr(file::Column::OwnerId, Expr::value(owner.id))
        .filter(file::Column::OwnerId.eq(target.id.as_str()))
        .exec(&txn)
        .await?;
    user::Entity::delete_by_id(target.id).exec(&txn).await?;
    txn.commit().await?;
    Ok(true)
}
