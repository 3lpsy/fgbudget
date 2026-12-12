use chrono::{DateTime, Utc};
use fgbudget_orm::transaction_detail::{ActiveModel, Column, Entity};
use sea_orm::ActiveValue::Set;
use sea_orm::sea_query::OnConflict;
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter};

use crate::MailError;

/// The longest details text: a long text beside the short notes.
pub const MAX_DETAILS_CHARS: usize = 20_000;

/// A transaction's details.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Details {
    pub text: String,
    pub updated_at: DateTime<Utc>,
}

fn ensure_text(text: &str) -> Result<(), MailError> {
    let has_control = text
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\t' | '\r'));
    if text.chars().count() > MAX_DETAILS_CHARS || has_control {
        return Err(MailError::Invalid(
            "details are at most 20000 characters of text",
        ));
    }
    Ok(())
}

pub async fn find_details<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    transaction_id: &str,
) -> Result<Option<Details>, MailError> {
    let key = (file_id.to_owned(), transaction_id.to_owned());
    let row = Entity::find_by_id(key).one(db).await?;
    Ok(row.map(|row| Details {
        text: row.text,
        updated_at: row.updated_at,
    }))
}

/// Replaces a transaction's details; an empty text removes them.
pub async fn put_details<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    transaction_id: &str,
    text: &str,
    at: DateTime<Utc>,
) -> Result<(), MailError> {
    ensure_text(text)?;
    if text.trim().is_empty() {
        Entity::delete_many()
            .filter(Column::FileId.eq(file_id))
            .filter(Column::TransactionId.eq(transaction_id))
            .exec(db)
            .await?;
        return Ok(());
    }
    let row = ActiveModel {
        file_id: Set(file_id.to_owned()),
        transaction_id: Set(transaction_id.to_owned()),
        text: Set(text.to_owned()),
        updated_at: Set(at),
    };
    let replace = OnConflict::columns([Column::FileId, Column::TransactionId])
        .update_columns([Column::Text, Column::UpdatedAt])
        .to_owned();
    Entity::insert(row)
        .on_conflict(replace)
        .exec_without_returning(db)
        .await?;
    Ok(())
}

/// Gives a transaction details only when it has none: what a person wrote is never replaced.
pub async fn fill_details<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    transaction_id: &str,
    text: &str,
    at: DateTime<Utc>,
) -> Result<bool, MailError> {
    let text: String = text.chars().take(MAX_DETAILS_CHARS).collect();
    ensure_text(&text)?;
    if text.trim().is_empty() {
        return Ok(false);
    }
    let row = ActiveModel {
        file_id: Set(file_id.to_owned()),
        transaction_id: Set(transaction_id.to_owned()),
        text: Set(text),
        updated_at: Set(at),
    };
    let keep = OnConflict::columns([Column::FileId, Column::TransactionId])
        .do_nothing()
        .to_owned();
    let done = Entity::insert(row)
        .on_conflict(keep)
        .exec_without_returning(db)
        .await?;
    Ok(done == 1)
}
