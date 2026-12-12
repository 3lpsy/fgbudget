use chrono::{DateTime, Utc};
use fgbudget_orm::savings_goal;
use sea_orm::sea_query::OnConflict;
use sea_orm::{ActiveValue::Set, ConnectionTrait, EntityTrait};

use crate::QueryError;
use crate::validate::{ensure, is_id};

const MAX_GROUP_ID_CHARS: usize = 128;

/// The savings goal of a file, if it has one.
pub async fn find_savings_goal<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
) -> Result<Option<savings_goal::Model>, QueryError> {
    if !is_id(file_id) {
        return Ok(None);
    }
    Ok(savings_goal::Entity::find_by_id(file_id).one(db).await?)
}

/// Sets the one goal of a file, replacing any it had. The caller has checked that the group
/// is one of the budget's; here only its shape and a positive target are.
pub async fn set_savings_goal<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    group_id: &str,
    target: i64,
    now: DateTime<Utc>,
) -> Result<(), QueryError> {
    ensure(is_id(file_id), "file id is malformed")?;
    let is_group = !group_id.is_empty()
        && group_id.chars().count() <= MAX_GROUP_ID_CHARS
        && !group_id.chars().any(char::is_control);
    ensure(is_group, "group id must be 1 to 128 printable characters")?;
    ensure(target > 0, "a savings target is more than zero")?;
    let row = savings_goal::ActiveModel {
        file_id: Set(file_id.to_owned()),
        group_id: Set(group_id.to_owned()),
        target: Set(target),
        updated_at: Set(now),
    };
    let replace = OnConflict::column(savings_goal::Column::FileId)
        .update_columns([
            savings_goal::Column::GroupId,
            savings_goal::Column::Target,
            savings_goal::Column::UpdatedAt,
        ])
        .to_owned();
    savings_goal::Entity::insert(row)
        .on_conflict(replace)
        .exec_without_returning(db)
        .await?;
    Ok(())
}

/// Removes a file's goal and says whether it had one.
pub async fn delete_savings_goal<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
) -> Result<bool, QueryError> {
    if !is_id(file_id) {
        return Ok(false);
    }
    let deleted = savings_goal::Entity::delete_by_id(file_id).exec(db).await?;
    Ok(deleted.rows_affected == 1)
}
