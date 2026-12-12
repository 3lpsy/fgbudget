use chrono::{DateTime, Utc};
use fgbudget_orm::mail_setting::{ActiveModel, Column, Entity};
use sea_orm::ActiveValue::Set;
use sea_orm::sea_query::OnConflict;
use sea_orm::{ConnectionTrait, EntityTrait};

use crate::MailError;

/// The account a transaction made from mail goes in, unless a rule names one.
pub async fn mail_account<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
) -> Result<Option<String>, MailError> {
    let row = Entity::find_by_id(file_id.to_owned()).one(db).await?;
    Ok(row.and_then(|row| row.account_id))
}

pub async fn set_mail_account<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    account_id: Option<String>,
    at: DateTime<Utc>,
) -> Result<(), MailError> {
    let row = ActiveModel {
        file_id: Set(file_id.to_owned()),
        account_id: Set(account_id),
        updated_at: Set(at),
    };
    let replace = OnConflict::column(Column::FileId)
        .update_columns([Column::AccountId, Column::UpdatedAt])
        .to_owned();
    Entity::insert(row)
        .on_conflict(replace)
        .exec_without_returning(db)
        .await?;
    Ok(())
}
