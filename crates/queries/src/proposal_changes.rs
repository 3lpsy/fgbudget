use chrono::{DateTime, Utc};
use fgbudget_orm::proposal::{Column, Entity, State};
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, sea_query::Expr};

use crate::QueryError;
use crate::proposals::{ensure_basis, ensure_preview};
use crate::validate::{ensure, is_id};

const MAX_REASON_CHARS: usize = 500;
const MAX_UNDO_BYTES: usize = 512 * 1024;

fn of_file(file_id: &str, id: &str) -> Result<sea_orm::UpdateMany<Entity>, QueryError> {
    ensure(is_id(file_id) && is_id(id), "id is malformed")?;
    Ok(Entity::update_many()
        .filter(Column::Id.eq(id))
        .filter(Column::FileId.eq(file_id)))
}

/// Moves a pending proposal that has not run out to `to`, decided now by `user_id`. False
/// when it was not pending: the one conditional update that keeps two decisions apart.
pub async fn decide_proposal<C: ConnectionTrait>(
    db: &C,
    (file_id, id): (&str, &str),
    to: State,
    user_id: Option<&str>,
    now: DateTime<Utc>,
) -> Result<bool, QueryError> {
    ensure(
        matches!(to, State::Approved | State::Rejected),
        "a pending proposal is approved or rejected",
    )?;
    let decided = of_file(file_id, id)?
        .col_expr(Column::State, Expr::value(to.as_str()))
        .col_expr(Column::DecidedAt, Expr::value(now))
        .col_expr(Column::DecidedBy, Expr::value(user_id.map(str::to_owned)))
        .filter(Column::State.eq(State::Pending.as_str()))
        .filter(Column::ExpiresAt.gt(now))
        .exec(db)
        .await?;
    Ok(decided.rows_affected == 1)
}

/// Ends an approved proposal: applied with what takes it back, or failed with the reason.
pub async fn settle_proposal<C: ConnectionTrait>(
    db: &C,
    (file_id, id): (&str, &str),
    to: State,
    reason: Option<&str>,
    undo: Option<&str>,
) -> Result<bool, QueryError> {
    ensure(
        matches!(to, State::Applied | State::Failed),
        "an approved proposal ends applied or failed",
    )?;
    ensure(
        undo.is_none_or(|undo| undo.len() <= MAX_UNDO_BYTES),
        "undo must be at most 524288 bytes",
    )?;
    let reason = reason.map(|reason| reason.chars().take(MAX_REASON_CHARS).collect::<String>());
    let settled = of_file(file_id, id)?
        .col_expr(Column::State, Expr::value(to.as_str()))
        .col_expr(Column::Reason, Expr::value(reason))
        .col_expr(Column::Undo, Expr::value(undo.map(str::to_owned)))
        .filter(Column::State.eq(State::Approved.as_str()))
        .exec(db)
        .await?;
    Ok(settled.rows_affected == 1)
}

/// Puts an approved proposal back to pending with the preview of the budget as it now is:
/// the approval was of a preview the budget had moved away from.
pub async fn revise_proposal<C: ConnectionTrait>(
    db: &C,
    (file_id, id): (&str, &str),
    preview: &str,
    basis: &str,
    now: DateTime<Utc>,
) -> Result<bool, QueryError> {
    ensure_preview(preview)?;
    ensure_basis(basis)?;
    let none = None::<String>;
    let revised = of_file(file_id, id)?
        .col_expr(Column::State, Expr::value(State::Pending.as_str()))
        .col_expr(Column::Preview, Expr::value(preview))
        .col_expr(Column::Basis, Expr::value(basis))
        .col_expr(Column::RevisedAt, Expr::value(now))
        .col_expr(Column::DecidedAt, Expr::value(None::<DateTime<Utc>>))
        .col_expr(Column::DecidedBy, Expr::value(none))
        .filter(Column::State.eq(State::Approved.as_str()))
        .exec(db)
        .await?;
    Ok(revised.rows_affected == 1)
}

/// Expires every pending proposal past its time. Returns how many.
pub async fn expire_proposals<C: ConnectionTrait>(
    db: &C,
    now: DateTime<Utc>,
) -> Result<u64, QueryError> {
    let expired = Entity::update_many()
        .col_expr(Column::State, Expr::value(State::Expired.as_str()))
        .filter(Column::State.eq(State::Pending.as_str()))
        .filter(Column::ExpiresAt.lte(now))
        .exec(db)
        .await?;
    Ok(expired.rows_affected)
}

/// Fails every proposal an approval claimed before `before` and never settled: the server
/// stopped while applying it, and nobody knows how far it got.
pub async fn fail_interrupted_proposals<C: ConnectionTrait>(
    db: &C,
    before: DateTime<Utc>,
    reason: &str,
) -> Result<u64, QueryError> {
    let failed = Entity::update_many()
        .col_expr(Column::State, Expr::value(State::Failed.as_str()))
        .col_expr(Column::Reason, Expr::value(reason))
        .filter(Column::State.eq(State::Approved.as_str()))
        .filter(Column::DecidedAt.lt(before))
        .exec(db)
        .await?;
    Ok(failed.rows_affected)
}

/// Retention: deletes the proposals that ended (in any state but pending or approved) and
/// were made before `older_than`. Returns how many went.
pub async fn prune_proposals<C: ConnectionTrait>(
    db: &C,
    older_than: DateTime<Utc>,
) -> Result<u64, QueryError> {
    let open = [State::Pending.as_str(), State::Approved.as_str()];
    let pruned = Entity::delete_many()
        .filter(Column::State.is_not_in(open))
        .filter(Column::CreatedAt.lt(older_than))
        .exec(db)
        .await?;
    Ok(pruned.rows_affected)
}
