use chrono::{DateTime, Utc};
use fgbudget_orm::proposal::{self, Column, Entity, Origin, State};
use sea_orm::sea_query::{Expr, ExprTrait, Func, Query};
use sea_orm::{
    ColumnTrait, ConnectionTrait, DbErr, EntityTrait, FromQueryResult, PaginatorTrait, QueryFilter,
    QuerySelect, QueryTrait, Select, Value,
};

use crate::validate::{ensure, is_id, is_label};
use crate::{QueryError, new_uuid};

/// The longest note a proposer leaves, in characters.
pub const MAX_PROPOSAL_NOTE_CHARS: usize = 500;
const MAX_ACTION_BYTES: usize = 512 * 1024;
const MAX_PREVIEW_BYTES: usize = 512 * 1024;
const MAX_KIND_CHARS: usize = 32;
const MAX_REF_CHARS: usize = 128;
const BASIS_HEX_CHARS: usize = 64;

/// A proposal to store, already validated and previewed against its budget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewProposal {
    pub file_id: String,
    pub origin: Origin,
    pub origin_ref: Option<String>,
    pub user_id: Option<String>,
    pub kind: String,
    pub action: String,
    pub preview: String,
    pub basis: String,
    pub note: String,
    pub expires_at: DateTime<Utc>,
}

pub(crate) fn ensure_basis(basis: &str) -> Result<(), QueryError> {
    let is_digest = basis.len() == BASIS_HEX_CHARS && basis.bytes().all(|b| b.is_ascii_hexdigit());
    ensure(is_digest, "basis must be a SHA-256 in hex")
}

pub(crate) fn ensure_preview(preview: &str) -> Result<(), QueryError> {
    ensure(
        !preview.is_empty() && preview.len() <= MAX_PREVIEW_BYTES,
        "preview must be 1..524288 bytes",
    )
}

/// Stores a pending proposal unless its file already has `max_pending` waiting; None then.
/// The count and the insert are one statement, so creates racing at the bound cannot both
/// pass it: SQLite takes the write lock before the statement reads.
pub async fn insert_proposal<C: ConnectionTrait>(
    db: &C,
    new: NewProposal,
    now: DateTime<Utc>,
    max_pending: u32,
) -> Result<Option<proposal::Model>, QueryError> {
    ensure(is_id(&new.file_id), "file id is malformed")?;
    ensure(is_label(&new.kind, MAX_KIND_CHARS), "kind is malformed")?;
    if let Some(reference) = &new.origin_ref {
        ensure(
            is_label(reference, MAX_REF_CHARS),
            "origin reference must be 1..128 characters without control characters",
        )?;
    }
    if let Some(user_id) = &new.user_id {
        ensure(is_id(user_id), "user id is malformed")?;
    }
    ensure(
        !new.action.is_empty() && new.action.len() <= MAX_ACTION_BYTES,
        "action must be 1..524288 bytes",
    )?;
    ensure_preview(&new.preview)?;
    ensure_basis(&new.basis)?;
    let is_note = new.note.chars().count() <= MAX_PROPOSAL_NOTE_CHARS
        && !new.note.chars().any(char::is_control);
    ensure(
        is_note,
        "note must be at most 500 characters without control characters",
    )?;
    ensure(new.expires_at > now, "a proposal expires after it is made")?;
    let full = waiting(&new.file_id, now)
        .select_only()
        .column_as(Expr::from(Func::count(Expr::col(Column::Id))), "waiting")
        .into_query();
    // The columns left out start empty: reason, undo and the decision.
    let columns = [
        Column::Id,
        Column::FileId,
        Column::Origin,
        Column::OriginRef,
        Column::UserId,
        Column::Kind,
        Column::Action,
        Column::Preview,
        Column::Basis,
        Column::Note,
        Column::State,
        Column::CreatedAt,
        Column::ExpiresAt,
    ];
    let values: [Value; 13] = [
        new_uuid()?.into(),
        new.file_id.into(),
        new.origin.as_str().into(),
        new.origin_ref.into(),
        new.user_id.into(),
        new.kind.into(),
        new.action.into(),
        new.preview.into(),
        new.basis.into(),
        new.note.into(),
        State::Pending.as_str().into(),
        now.into(),
        new.expires_at.into(),
    ];
    let row = Query::select()
        .exprs(values.map(Expr::value))
        .and_where(Expr::from(full).lt(i64::from(max_pending)))
        .to_owned();
    let mut insert = Query::insert();
    insert
        .into_table(Entity)
        .columns(columns)
        .select_from(row)
        .map_err(|error| DbErr::Custom(error.to_string()))?
        .returning_all();
    let stored = db.query_one(&insert).await?;
    Ok(stored
        .map(|row| proposal::Model::from_query_result(&row, ""))
        .transpose()?)
}

/// A file's proposals that wait for a person: pending and not yet past their time.
fn waiting(file_id: &str, now: DateTime<Utc>) -> Select<Entity> {
    Entity::find()
        .filter(Column::FileId.eq(file_id))
        .filter(Column::State.eq(State::Pending.as_str()))
        .filter(Column::ExpiresAt.gt(now))
}

/// One proposal of a file, in any state. A malformed id names nothing.
pub async fn find_proposal<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    id: &str,
) -> Result<Option<proposal::Model>, QueryError> {
    if !is_id(file_id) || !is_id(id) {
        return Ok(None);
    }
    Ok(Entity::find_by_id(id)
        .filter(Column::FileId.eq(file_id))
        .one(db)
        .await?)
}

/// How many of a file's proposals wait for a person: pending and not yet past their time.
pub async fn count_pending_proposals<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    now: DateTime<Utc>,
) -> Result<u64, QueryError> {
    ensure(is_id(file_id), "file id is malformed")?;
    Ok(waiting(file_id, now).count(db).await?)
}
