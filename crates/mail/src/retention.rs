use chrono::{DateTime, Utc};
use fgbudget_orm::{DbConnection, begin_write, mail_attachment, mail_content, mail_message};
use sea_orm::sea_query::Expr;
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, QuerySelect};

use crate::{IgnoredBy, MailError};

const BATCH: u64 = 500;
const MAX_BATCHES: u32 = 40;

/// Removes the text and the kept attachment bytes of messages that arrived before
/// `older_than`; their rows stay. Returns how many messages lost them.
pub async fn prune_contents(
    db: &DbConnection,
    older_than: DateTime<Utc>,
) -> Result<u64, MailError> {
    let mut pruned = 0;
    for _ in 0..MAX_BATCHES {
        let ids: Vec<String> = mail_content::Entity::find()
            .select_only()
            .column(mail_content::Column::MailId)
            .filter(mail_content::Column::CreatedAt.lt(older_than))
            .limit(BATCH)
            .into_tuple()
            .all(db)
            .await?;
        if ids.is_empty() {
            break;
        }
        let write = begin_write(db).await?;
        mail_attachment::Entity::update_many()
            .col_expr(
                mail_attachment::Column::Bytes,
                Expr::value(Option::<Vec<u8>>::None),
            )
            .filter(mail_attachment::Column::MailId.is_in(ids.iter().map(String::as_str)))
            .exec(&write)
            .await?;
        let gone = mail_content::Entity::delete_many()
            .filter(mail_content::Column::MailId.is_in(ids.iter().map(String::as_str)))
            .exec(&write)
            .await?;
        write.commit().await?;
        pruned += gone.rows_affected;
    }
    Ok(pruned)
}

/// Deletes the rows of refused messages kept since before `older_than`: they hold only who
/// tried, and strangers must not grow the database without end. Returns how many went.
pub async fn prune_refused(db: &DbConnection, older_than: DateTime<Utc>) -> Result<u64, MailError> {
    let gone = mail_message::Entity::delete_many()
        .filter(mail_message::Column::IgnoredBy.eq(IgnoredBy::Refused.as_str()))
        .filter(mail_message::Column::CreatedAt.lt(older_than))
        .exec(db)
        .await?;
    Ok(gone.rows_affected)
}
