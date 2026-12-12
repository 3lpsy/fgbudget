use fgbudget_orm::declared_notice;
use fgbudget_orm::declared_row::{self, Kind};
use sea_orm::{
    ActiveValue::Set, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, sea_query::OnConflict,
};

use crate::QueryError;
use crate::account_kinds::ACCOUNT_KINDS;
use crate::validate::{ensure, is_id, is_token};

const MAX_KEY_BYTES: usize = 64;
const MAX_ROW_ID_BYTES: usize = 128;
const MAX_NAME_CHARS: usize = 512;
const MAX_TOLD_BYTES: usize = 64 * 1024;

/// Every row a file's declared keys stand for.
pub async fn list_declared_rows<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
) -> Result<Vec<declared_row::Model>, QueryError> {
    if !is_id(file_id) {
        return Ok(Vec::new());
    }
    Ok(declared_row::Entity::find()
        .filter(declared_row::Column::FileId.eq(file_id))
        .all(db)
        .await?)
}

/// A declared key, or nothing: the first of a list has no key before it.
fn is_key_or_empty(value: &str) -> bool {
    value.is_empty() || is_token(value, MAX_KEY_BYTES)
}

/// Records the row a declared key stands for and what was applied to it, replacing the
/// key's record.
pub async fn save_declared_row<C: ConnectionTrait>(
    db: &C,
    row: declared_row::Model,
) -> Result<(), QueryError> {
    ensure(is_id(&row.file_id), "file id is malformed")?;
    ensure(
        is_token(&row.key, MAX_KEY_BYTES),
        "declared key is malformed",
    )?;
    ensure(
        is_token(&row.row_id, MAX_ROW_ID_BYTES),
        "row id is malformed",
    )?;
    let is_name = |name: &String| {
        name.chars().count() <= MAX_NAME_CHARS && !name.chars().any(char::is_control)
    };
    ensure(
        row.applied_name.as_ref().is_none_or(is_name),
        "applied name is malformed",
    )?;
    let is_key = |key: &String| is_key_or_empty(key);
    ensure(
        row.applied_group.as_ref().is_none_or(is_key)
            && row.applied_after.as_ref().is_none_or(is_key),
        "applied key is malformed",
    )?;
    let is_kind = |kind: &String| ACCOUNT_KINDS.contains(&kind.as_str());
    ensure(
        row.applied_kind.as_ref().is_none_or(is_kind),
        "unknown account kind",
    )?;
    let keys = [
        declared_row::Column::FileId,
        declared_row::Column::Kind,
        declared_row::Column::Key,
    ];
    let replace = OnConflict::columns(keys)
        .update_columns([
            declared_row::Column::RowId,
            declared_row::Column::Removed,
            declared_row::Column::AppliedName,
            declared_row::Column::AppliedGroup,
            declared_row::Column::AppliedAfter,
            declared_row::Column::AppliedHidden,
            declared_row::Column::AppliedKind,
            declared_row::Column::AppliedOffBudget,
        ])
        .to_owned();
    let row = declared_row::ActiveModel {
        file_id: Set(row.file_id),
        kind: Set(row.kind),
        key: Set(row.key),
        row_id: Set(row.row_id),
        removed: Set(row.removed),
        applied_name: Set(row.applied_name),
        applied_group: Set(row.applied_group),
        applied_after: Set(row.applied_after),
        applied_hidden: Set(row.applied_hidden),
        applied_kind: Set(row.applied_kind),
        applied_off_budget: Set(row.applied_off_budget),
    };
    declared_row::Entity::insert(row)
        .on_conflict(replace)
        .exec_without_returning(db)
        .await?;
    Ok(())
}

/// Forgets a key's record: the key left the declaration, or its deleted row is to be made
/// again.
pub async fn delete_declared_row<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    kind: Kind,
    key: &str,
) -> Result<(), QueryError> {
    ensure(is_id(file_id), "file id is malformed")?;
    declared_row::Entity::delete_many()
        .filter(declared_row::Column::FileId.eq(file_id))
        .filter(declared_row::Column::Kind.eq(kind))
        .filter(declared_row::Column::Key.eq(key))
        .exec(db)
        .await?;
    Ok(())
}

/// Which declared rows of a file people were last told are not applied; empty when none.
pub async fn declared_notice_told<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
) -> Result<String, QueryError> {
    if !is_id(file_id) {
        return Ok(String::new());
    }
    let row = declared_notice::Entity::find_by_id(file_id.to_owned())
        .one(db)
        .await?;
    Ok(row.map(|row| row.told).unwrap_or_default())
}

/// Remembers which declared rows of a file people were told are not applied.
pub async fn set_declared_notice_told<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    told: &str,
) -> Result<(), QueryError> {
    ensure(is_id(file_id), "file id is malformed")?;
    let is_text =
        told.len() <= MAX_TOLD_BYTES && !told.chars().any(|c| c.is_control() && c != '\n');
    ensure(is_text, "the told rows are malformed")?;
    let row = declared_notice::ActiveModel {
        file_id: Set(file_id.to_owned()),
        told: Set(told.to_owned()),
    };
    let replace = OnConflict::column(declared_notice::Column::FileId)
        .update_column(declared_notice::Column::Told)
        .to_owned();
    declared_notice::Entity::insert(row)
        .on_conflict(replace)
        .exec_without_returning(db)
        .await?;
    Ok(())
}
