use chrono::Utc;
use fgbudget_orm::file;
use sea_orm::{
    ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder, sea_query::Expr,
};

use crate::QueryError;
use crate::validate::is_id;

/// The file with this id, soft-deleted or not: the caller decides what a deleted one is told.
pub async fn find_file<C: ConnectionTrait>(
    db: &C,
    id: &str,
) -> Result<Option<file::Model>, QueryError> {
    if !is_id(id) {
        return Ok(None);
    }
    Ok(file::Entity::find_by_id(id).one(db).await?)
}

/// Hands a file to another user and says whether there was such a file. The user must exist:
/// the foreign key refuses one who does not.
pub async fn set_file_owner<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    user_id: &str,
) -> Result<bool, QueryError> {
    let updated = file::Entity::update_many()
        .col_expr(file::Column::OwnerId, Expr::value(user_id))
        .col_expr(file::Column::UpdatedAt, Expr::value(Utc::now()))
        .filter(file::Column::Id.eq(file_id))
        .exec(db)
        .await?;
    Ok(updated.rows_affected == 1)
}

/// Every file a worker may run on: not deleted and with a sync group, so with a live copy.
pub async fn list_synced_files<C: ConnectionTrait>(db: &C) -> Result<Vec<file::Model>, QueryError> {
    Ok(file::Entity::find()
        .filter(file::Column::Deleted.eq(false))
        .filter(file::Column::GroupId.is_not_null())
        .order_by_asc(file::Column::Id)
        .all(db)
        .await?)
}
