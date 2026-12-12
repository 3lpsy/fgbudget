use chrono::{DateTime, Utc};
use fgbudget_orm::mail_message::{Column, Entity};
use sea_orm::sea_query::Expr;
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter};

use crate::QueryError;
use crate::validate::{ensure, is_id, is_label};

const MAX_TRANSACTION_ID_CHARS: usize = 128;

/// Points the mail tied to transaction `from` at `to`, the row a merge kept, so a message
/// stays tied to what it is about when the row it matched or made is merged away.
pub(crate) async fn move_mail_links<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    (from, to): (&str, &str),
    at: DateTime<Utc>,
) -> Result<u64, QueryError> {
    ensure(is_id(file_id), "file id is malformed")?;
    let is_row = |id: &str| is_label(id, MAX_TRANSACTION_ID_CHARS);
    ensure(is_row(from) && is_row(to), "transaction id is malformed")?;
    let moved = Entity::update_many()
        .col_expr(Column::TransactionId, Expr::value(to))
        .col_expr(Column::UpdatedAt, Expr::value(at))
        .filter(Column::FileId.eq(file_id))
        .filter(Column::TransactionId.eq(from))
        .exec(db)
        .await?;
    Ok(moved.rows_affected)
}
