use chrono::{DateTime, Utc};
use fgbudget_orm::recurring_suggestion::{self, Column, Entity, State};
use sea_orm::sea_query::{Expr, OnConflict};
use sea_orm::{
    ActiveValue::Set, ColumnTrait, Condition, ConnectionTrait, EntityTrait, PaginatorTrait,
    QueryFilter, QueryOrder, QuerySelect,
};

use crate::QueryError;
use crate::validate::{MAX_IDS, ensure, ensure_page_limit, is_id};

const MAX_FINGERPRINT_CHARS: usize = 512;
const MAX_PAYLOAD_BYTES: usize = 64 * 1024;

/// A series to keep as an open suggestion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundSeries {
    pub id: String,
    pub fingerprint: String,
    /// 0 to 100.
    pub confidence: u8,
    pub payload: String,
}

/// Stores what a scan found, in three statements. A fingerprint already known keeps its
/// state, so a dismissed or confirmed series stays so; an open one takes the newer figures,
/// and an open one the scan no longer found is removed. Returns how many are new.
pub async fn keep_recurring_suggestions<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    found: &[FoundSeries],
    now: DateTime<Utc>,
) -> Result<u64, QueryError> {
    ensure(is_id(file_id), "file id is malformed")?;
    ensure(found.len() <= MAX_IDS, "at most 1000 series")?;
    for series in found {
        ensure(is_id(&series.id), "suggestion id is malformed")?;
        let is_print = !series.fingerprint.is_empty()
            && series.fingerprint.chars().count() <= MAX_FINGERPRINT_CHARS
            && !series.fingerprint.chars().any(char::is_control);
        ensure(
            is_print,
            "fingerprint must be 1 to 512 printable characters",
        )?;
        ensure(series.confidence <= 100, "confidence is 0 to 100")?;
        ensure(
            series.payload.len() <= MAX_PAYLOAD_BYTES,
            "payload must be at most 65536 bytes",
        )?;
    }
    let prints = found.iter().map(|series| series.fingerprint.as_str());
    let gone = Entity::delete_many()
        .filter(Column::FileId.eq(file_id))
        .filter(Column::State.eq(State::Open.as_str()))
        .filter(Column::Fingerprint.is_not_in(prints));
    gone.exec(db).await?;
    if found.is_empty() {
        return Ok(0);
    }
    let known: Vec<String> = Entity::find()
        .select_only()
        .column(Column::Fingerprint)
        .filter(Column::FileId.eq(file_id))
        .filter(Column::Fingerprint.is_in(found.iter().map(|series| series.fingerprint.as_str())))
        .into_tuple()
        .all(db)
        .await?;
    let new = found
        .iter()
        .filter(|series| !known.contains(&series.fingerprint))
        .count();
    let rows = found
        .iter()
        .map(|series| recurring_suggestion::ActiveModel {
            id: Set(series.id.clone()),
            file_id: Set(file_id.to_owned()),
            fingerprint: Set(series.fingerprint.clone()),
            state: Set(State::Open.as_str().to_owned()),
            confidence: Set(i32::from(series.confidence)),
            payload: Set(series.payload.clone()),
            created_at: Set(now),
            updated_at: Set(now),
        });
    let refresh = OnConflict::columns([Column::FileId, Column::Fingerprint])
        .update_columns([Column::Confidence, Column::Payload, Column::UpdatedAt])
        .action_and_where(Column::State.eq(State::Open.as_str()))
        .to_owned();
    Entity::insert_many(rows)
        .on_conflict(refresh)
        .exec_without_returning(db)
        .await?;
    Ok(u64::try_from(new).unwrap_or(u64::MAX))
}

async fn count_open<C: ConnectionTrait>(db: &C, file_id: &str) -> Result<u64, QueryError> {
    Ok(Entity::find()
        .filter(Column::FileId.eq(file_id))
        .filter(Column::State.eq(State::Open.as_str()))
        .count(db)
        .await?)
}

/// How many suggestions of a file wait for a person.
pub async fn count_recurring_suggestions<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
) -> Result<u64, QueryError> {
    if !is_id(file_id) {
        return Ok(0);
    }
    count_open(db, file_id).await
}

/// One page of a file's open suggestions, surest first and then by id, read one past `limit`.
/// `after` is the last row of the page before: its confidence and id.
pub async fn page_recurring_suggestions<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    after: Option<(u8, &str)>,
    limit: u32,
) -> Result<Vec<recurring_suggestion::Model>, QueryError> {
    ensure(is_id(file_id), "file id is malformed")?;
    ensure_page_limit(limit)?;
    let mut wanted = Condition::all()
        .add(Column::FileId.eq(file_id))
        .add(Column::State.eq(State::Open.as_str()));
    if let Some((confidence, id)) = after {
        ensure(is_id(id), "the cursor's id is malformed")?;
        let confidence = i32::from(confidence);
        let same = Condition::all()
            .add(Column::Confidence.eq(confidence))
            .add(Column::Id.gt(id));
        wanted = wanted.add(
            Condition::any()
                .add(Column::Confidence.lt(confidence))
                .add(same),
        );
    }
    Ok(Entity::find()
        .filter(wanted)
        .order_by_desc(Column::Confidence)
        .order_by_asc(Column::Id)
        .limit(u64::from(limit) + 1)
        .all(db)
        .await?)
}

/// The open suggestions among `ids`, in one read.
pub async fn open_recurring_suggestions<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    ids: &[String],
) -> Result<Vec<recurring_suggestion::Model>, QueryError> {
    recurring_suggestions_in_state(db, file_id, ids, State::Open.as_str()).await
}

pub async fn recurring_suggestions_in_state<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    ids: &[String],
    state: &str,
) -> Result<Vec<recurring_suggestion::Model>, QueryError> {
    ensure(is_id(file_id), "file id is malformed")?;
    ensure(ids.len() <= MAX_IDS, "at most 1000 ids")?;
    ensure(ids.iter().all(|id| is_id(id)), "id is malformed")?;
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(Entity::find()
        .filter(Column::FileId.eq(file_id))
        .filter(Column::State.eq(state))
        .filter(Column::Id.is_in(ids.iter().map(String::as_str)))
        .all(db)
        .await?)
}

/// Moves open suggestions to `to` (or a decided one back to open, for an undo) and returns
/// how many moved.
pub async fn move_recurring_suggestions<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    ids: &[String],
    (from, to): (State, State),
    now: DateTime<Utc>,
) -> Result<u64, QueryError> {
    ensure(is_id(file_id), "file id is malformed")?;
    ensure(ids.len() <= MAX_IDS, "at most 1000 ids")?;
    ensure(ids.iter().all(|id| is_id(id)), "id is malformed")?;
    if ids.is_empty() {
        return Ok(0);
    }
    let moved = Entity::update_many()
        .col_expr(Column::State, Expr::value(to.as_str()))
        .col_expr(Column::UpdatedAt, Expr::value(now))
        .filter(Column::FileId.eq(file_id))
        .filter(Column::State.eq(from.as_str()))
        .filter(Column::Id.is_in(ids.iter().map(String::as_str)))
        .exec(db)
        .await?;
    Ok(moved.rows_affected)
}
