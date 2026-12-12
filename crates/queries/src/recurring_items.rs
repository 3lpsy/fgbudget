use chrono::{DateTime, Utc};
use fgbudget_orm::recurring_item::{self, Column, Entity, Status};
use fgbudget_orm::recurring_suggestion::State;
use sea_orm::sea_query::OnConflict;
use sea_orm::{ActiveValue::Set, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter};

use crate::QueryError;
use crate::recurring_suggestions::move_recurring_suggestions;
use crate::validate::{MAX_IDS, ensure, is_id};

const MAX_ROW_ID_CHARS: usize = 128;

fn is_row_id(id: &str) -> bool {
    !id.is_empty() && id.chars().count() <= MAX_ROW_ID_CHARS && !id.chars().any(char::is_control)
}

/// What a person set for one schedule. `origin` is `detected`, `manual` or `client`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecurringItemSet {
    pub status: Status,
    pub origin: String,
    pub category_id: Option<String>,
    pub is_set_aside: bool,
    pub any_date: bool,
}

/// The metadata stored alongside the schedule changes from one edit.
pub enum RecurringRecord {
    Set(String, RecurringItemSet),
    Remove(String),
    /// Suggestions confirmed: the rows of the items they made, and the suggestions' ids.
    Confirmed(Vec<(String, RecurringItemSet)>, Vec<String>),
    /// A decision taken back: the items it made, and its suggestions, open again from `State`.
    Undone(Vec<String>, Vec<String>, State),
}

impl RecurringRecord {
    pub async fn save<C: ConnectionTrait>(self, db: &C, file: &str) -> Result<(), QueryError> {
        let now = Utc::now();
        match self {
            Self::Set(id, set) => set_recurring_item(db, (file, &id), &set, now).await,
            Self::Remove(id) => delete_recurring_item(db, file, &id).await.map(|_| ()),
            Self::Confirmed(items, suggestions) => {
                set_recurring_items(db, file, &items, now).await?;
                let moved = (State::Open, State::Confirmed);
                move_recurring_suggestions(db, file, &suggestions, moved, now).await?;
                Ok(())
            }
            Self::Undone(items, suggestions, from) => {
                delete_recurring_items(db, file, &items).await?;
                let moved = (from, State::Open);
                move_recurring_suggestions(db, file, &suggestions, moved, now).await?;
                Ok(())
            }
        }
    }
}

/// Every row of a file: one read for a budget's schedules, which are few.
pub async fn recurring_items<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
) -> Result<Vec<recurring_item::Model>, QueryError> {
    if !is_id(file_id) {
        return Ok(Vec::new());
    }
    Ok(Entity::find()
        .filter(Column::FileId.eq(file_id))
        .all(db)
        .await?)
}

/// Sets a schedule's row, replacing what it had and keeping when it was first made.
pub async fn set_recurring_item<C: ConnectionTrait>(
    db: &C,
    (file_id, schedule_id): (&str, &str),
    set: &RecurringItemSet,
    now: DateTime<Utc>,
) -> Result<(), QueryError> {
    let one = [(schedule_id.to_owned(), set.clone())];
    set_recurring_items(db, file_id, &one, now).await
}

fn ensure_set(schedule_id: &str, set: &RecurringItemSet) -> Result<(), QueryError> {
    ensure(is_row_id(schedule_id), "schedule id is malformed")?;
    ensure(
        matches!(set.origin.as_str(), "detected" | "manual" | "client"),
        "origin is detected, manual or client",
    )?;
    ensure(
        set.category_id.as_deref().is_none_or(is_row_id),
        "category id is malformed",
    )
}

/// Sets many schedules' rows in one statement, as `set_recurring_item` sets one.
pub async fn set_recurring_items<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    rows: &[(String, RecurringItemSet)],
    now: DateTime<Utc>,
) -> Result<(), QueryError> {
    ensure(is_id(file_id), "file id is malformed")?;
    ensure(rows.len() <= MAX_IDS, "at most 1000 items")?;
    rows.iter()
        .try_for_each(|(schedule_id, set)| ensure_set(schedule_id, set))?;
    if rows.is_empty() {
        return Ok(());
    }
    let models = rows
        .iter()
        .map(|(schedule_id, set)| recurring_item::ActiveModel {
            file_id: Set(file_id.to_owned()),
            schedule_id: Set(schedule_id.clone()),
            status: Set(set.status.as_str().to_owned()),
            origin: Set(set.origin.clone()),
            category_id: Set(set.category_id.clone()),
            set_aside: Set(set.is_set_aside),
            any_date: Set(set.any_date),
            created_at: Set(now),
            updated_at: Set(now),
        });
    let replace = OnConflict::columns([Column::FileId, Column::ScheduleId])
        .update_columns([
            Column::Status,
            Column::CategoryId,
            Column::SetAside,
            Column::AnyDate,
            Column::UpdatedAt,
        ])
        .to_owned();
    Entity::insert_many(models)
        .on_conflict(replace)
        .exec_without_returning(db)
        .await?;
    Ok(())
}

/// Removes a schedule's row and says whether it had one.
pub async fn delete_recurring_item<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    schedule_id: &str,
) -> Result<bool, QueryError> {
    if !is_id(file_id) || !is_row_id(schedule_id) {
        return Ok(false);
    }
    let deleted = Entity::delete_many()
        .filter(Column::FileId.eq(file_id))
        .filter(Column::ScheduleId.eq(schedule_id))
        .exec(db)
        .await?;
    Ok(deleted.rows_affected == 1)
}

/// Removes the rows of many schedules in one statement and says how many it removed.
pub async fn delete_recurring_items<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    schedule_ids: &[String],
) -> Result<u64, QueryError> {
    ensure(is_id(file_id), "file id is malformed")?;
    ensure(schedule_ids.len() <= MAX_IDS, "at most 1000 items")?;
    if schedule_ids.is_empty() {
        return Ok(0);
    }
    let deleted = Entity::delete_many()
        .filter(Column::FileId.eq(file_id))
        .filter(Column::ScheduleId.is_in(schedule_ids.iter().map(String::as_str)))
        .exec(db)
        .await?;
    Ok(deleted.rows_affected)
}
