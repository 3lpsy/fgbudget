use chrono::{DateTime, Utc};
use fgbudget_orm::inbox_item::{Column, Entity, Kind, STATE_OPEN, STATE_RESOLVED};
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, sea_query::Expr};

use crate::QueryError;
use crate::inbox_item_changes::ensure_resolution;
use crate::validate::{ensure, is_id};

/// Below SQLite's bound on the values one statement binds.
const FINDINGS_PER_STATEMENT: usize = 500;

/// Marks answered every open item of one kind about any of these transactions, in one
/// statement per `FINDINGS_PER_STATEMENT`, and returns how many were open.
pub async fn resolve_inbox_findings<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    kind: Kind,
    transaction_ids: &[String],
    resolution: &str,
    now: DateTime<Utc>,
) -> Result<u64, QueryError> {
    ensure(is_id(file_id), "file id is malformed")?;
    ensure_resolution(resolution)?;
    let mut resolved = 0;
    for ids in transaction_ids.chunks(FINDINGS_PER_STATEMENT) {
        let updated = Entity::update_many()
            .col_expr(Column::State, Expr::value(STATE_RESOLVED))
            .col_expr(Column::Resolution, Expr::value(resolution))
            .col_expr(Column::ResolvedAt, Expr::value(now))
            .filter(Column::FileId.eq(file_id))
            .filter(Column::Kind.eq(kind.as_str()))
            .filter(Column::State.eq(STATE_OPEN))
            .filter(Column::TransactionId.is_in(ids.iter().map(String::as_str)))
            .exec(db)
            .await?;
        resolved += updated.rows_affected;
    }
    Ok(resolved)
}

/// Closes as stale the open receipt items these messages opened, except the one on the
/// transaction a message is tied to now: a person moved its tie, or deleted it.
pub async fn close_message_receipts<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    mail_ids: &[String],
    tied_to: Option<&str>,
    now: DateTime<Utc>,
) -> Result<u64, QueryError> {
    ensure(is_id(file_id), "file id is malformed")?;
    ensure(
        mail_ids.iter().all(|id| is_id(id)),
        "message id is malformed",
    )?;
    let mut closed = 0;
    for ids in mail_ids.chunks(FINDINGS_PER_STATEMENT) {
        let mut update = Entity::update_many()
            .col_expr(Column::State, Expr::value(STATE_RESOLVED))
            .col_expr(Column::Resolution, Expr::value("stale"))
            .col_expr(Column::ResolvedAt, Expr::value(now))
            .filter(Column::FileId.eq(file_id))
            .filter(Column::Kind.eq(Kind::Receipt.as_str()))
            .filter(Column::State.eq(STATE_OPEN))
            .filter(Column::OtherId.is_in(ids.iter().map(String::as_str)));
        if let Some(transaction_id) = tied_to {
            update = update.filter(Column::TransactionId.ne(transaction_id));
        }
        closed += update.exec(db).await?.rows_affected;
    }
    Ok(closed)
}
