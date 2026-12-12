use chrono::Utc;
use fgbudget_orm::file;
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter,
    sea_query::Expr,
};

use crate::QueryError;
use crate::validate::{MAX_NAME_CHARS, ensure, is_id};

/// A first upload: the file as the uploading client named it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewFile {
    pub id: String,
    pub group_id: String,
    pub sync_version: Option<i16>,
    pub name: String,
    pub owner_id: String,
}

/// A budget name as clients send one: bounded, no control characters. Blank is allowed, as
/// upstream allows it.
pub fn is_file_name(name: &str) -> bool {
    name.chars().count() <= MAX_NAME_CHARS && !name.chars().any(char::is_control)
}

fn ensure_file_name(name: &str) -> Result<(), QueryError> {
    ensure(
        is_file_name(name),
        "file name must be at most 255 characters without control characters",
    )
}

/// Stores a file's first upload. `QueryError::Exists` when the id is taken, tombstones included.
pub async fn insert_file<C: ConnectionTrait>(
    db: &C,
    new: NewFile,
) -> Result<file::Model, QueryError> {
    ensure(is_id(&new.id), "file id is malformed")?;
    ensure(is_id(&new.group_id), "group id is malformed")?;
    ensure(is_id(&new.owner_id), "user id is malformed")?;
    ensure_file_name(&new.name)?;
    let now = Utc::now();
    let row = file::ActiveModel {
        id: Set(new.id),
        group_id: Set(Some(new.group_id)),
        sync_version: Set(new.sync_version),
        encrypt_meta: Set(None),
        name: Set(new.name),
        owner_id: Set(new.owner_id),
        deleted: Set(false),
        created_at: Set(now),
        updated_at: Set(now),
    };
    Ok(row.insert(db).await?)
}

/// What a later upload changes: the name and format always, the group when the file had been
/// reset and this upload starts a new one.
pub async fn update_uploaded_file<C: ConnectionTrait>(
    db: &C,
    file: file::Model,
    name: String,
    sync_version: Option<i16>,
    new_group_id: Option<String>,
) -> Result<file::Model, QueryError> {
    ensure_file_name(&name)?;
    let mut row: file::ActiveModel = file.into();
    if let Some(group_id) = new_group_id {
        ensure(is_id(&group_id), "group id is malformed")?;
        row.group_id = Set(Some(group_id));
    }
    row.name = Set(name);
    row.sync_version = Set(sync_version);
    row.updated_at = Set(Utc::now());
    Ok(row.update(db).await?)
}

pub async fn set_file_name<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    name: &str,
) -> Result<(), QueryError> {
    ensure_file_name(name)?;
    change(db, file_id, file::Column::Name, Expr::value(name)).await
}

/// Upstream's delete: the row stays as a tombstone, and so does everything stored for it.
pub async fn set_file_deleted<C: ConnectionTrait>(db: &C, file_id: &str) -> Result<(), QueryError> {
    change(db, file_id, file::Column::Deleted, Expr::value(true)).await
}

/// A reset: the file has no sync group until the next upload starts one.
pub async fn clear_file_group<C: ConnectionTrait>(db: &C, file_id: &str) -> Result<(), QueryError> {
    let no_group = Expr::value(Option::<String>::None);
    change(db, file_id, file::Column::GroupId, no_group).await
}

async fn change<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    column: file::Column,
    value: Expr,
) -> Result<(), QueryError> {
    file::Entity::update_many()
        .col_expr(column, value)
        .col_expr(file::Column::UpdatedAt, Expr::value(Utc::now()))
        .filter(file::Column::Id.eq(file_id))
        .exec(db)
        .await?;
    Ok(())
}
