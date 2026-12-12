use chrono::{DateTime, NaiveDate, Utc};
use fgbudget_orm::mail_message::{Column, Entity};
use fgbudget_orm::{DbConnection, begin_write, mail_attachment, mail_content};
use sea_orm::sea_query::Expr;
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter};

use crate::{IgnoredBy, MailError, Message, Reason, State};

/// A person's corrections. `Some(None)` clears a field; an outer `None` leaves it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Correction {
    pub merchant: Option<Option<String>>,
    pub amount: Option<i64>,
    pub date: Option<Option<NaiveDate>>,
    pub order_number: Option<Option<String>>,
    pub payee_id: Option<Option<String>>,
    pub category_id: Option<Option<String>>,
    pub account_id: Option<Option<String>>,
}

const PERSON: &str = "person";

impl Correction {
    /// Writes the corrections; what a person gives is marked as theirs.
    pub async fn apply<C: ConnectionTrait>(
        self,
        db: &C,
        message: &Message,
        at: DateTime<Utc>,
    ) -> Result<(), MailError> {
        let mut update = Entity::update_many();
        let by = || Expr::value(PERSON);
        if let Some(merchant) = self.merchant {
            update = update.col_expr(Column::Merchant, Expr::value(merchant));
            update = update.col_expr(Column::MerchantBy, by());
        }
        if let Some(amount) = self.amount {
            update = update.col_expr(Column::Amount, Expr::value(amount));
            update = update.col_expr(Column::AmountBy, by());
        }
        if let Some(date) = self.date {
            let date = date.map(|day| day.format("%Y-%m-%d").to_string());
            update = update.col_expr(Column::Date, Expr::value(date));
            update = update.col_expr(Column::DateBy, by());
        }
        if let Some(order) = self.order_number {
            update = update.col_expr(Column::OrderNumber, Expr::value(order));
        }
        let is_choice =
            self.payee_id.is_some() || self.category_id.is_some() || self.account_id.is_some();
        if self
            .category_id
            .as_ref()
            .is_some_and(|new| *new != message.choice.category_id)
        {
            update = update.col_expr(Column::PendingProposal, Expr::value(false));
        }
        if is_choice {
            update = update.col_expr(Column::ChosenBy, by());
        }
        for (column, value) in [
            (Column::PayeeId, self.payee_id),
            (Column::CategoryId, self.category_id),
            (Column::AccountId, self.account_id),
        ] {
            if let Some(value) = value {
                update = update.col_expr(column, Expr::value(value));
            }
        }
        update
            .col_expr(Column::UpdatedAt, Expr::value(at))
            .filter(Column::FileId.eq(message.file_id.as_str()))
            .filter(Column::Id.eq(message.id.as_str()))
            .exec(db)
            .await?;
        Ok(())
    }
}

/// Sets open messages aside by a person (`ignore` true), or takes that back: a message
/// returns to waiting when it had a reason, else to pending. Returns how many changed.
pub async fn set_ignored<C: ConnectionTrait>(
    db: &C,
    messages: &[Message],
    ignore: bool,
    at: DateTime<Utc>,
) -> Result<u32, MailError> {
    let mut changed = 0;
    for message in messages {
        let (from_states, to, by) = if ignore {
            (
                vec![State::Pending.as_str(), State::Attention.as_str()],
                State::Ignored,
                Some(IgnoredBy::Person),
            )
        } else if message.ignored_by == Some(IgnoredBy::Person) {
            let back = if message.reason.is_some() {
                State::Attention
            } else {
                State::Pending
            };
            (vec![State::Ignored.as_str()], back, None)
        } else {
            continue;
        };
        let done = Entity::update_many()
            .col_expr(Column::State, Expr::value(to.as_str()))
            .col_expr(
                Column::IgnoredBy,
                Expr::value(by.map(|by| by.as_str().to_owned())),
            )
            .col_expr(Column::UpdatedAt, Expr::value(at))
            .filter(Column::FileId.eq(message.file_id.as_str()))
            .filter(Column::Id.eq(message.id.as_str()))
            .filter(Column::State.is_in(from_states))
            .exec(db)
            .await?;
        changed += u32::try_from(done.rows_affected).unwrap_or_default();
    }
    Ok(changed)
}

/// Unties a message from a transaction a person said it is not about: it waits again with
/// `not_a_match`. Only while it is still matched to that transaction; false otherwise.
pub async fn set_match_aside<C: ConnectionTrait>(
    db: &C,
    (file_id, id): (&str, &str),
    transaction_id: &str,
    at: DateTime<Utc>,
) -> Result<bool, MailError> {
    let none = Expr::value(Option::<String>::None);
    let done = Entity::update_many()
        .col_expr(Column::State, Expr::value(State::Attention.as_str()))
        .col_expr(Column::Reason, Expr::value(Reason::NotAMatch.as_str()))
        .col_expr(Column::PendingProposal, Expr::value(false))
        .col_expr(Column::PendingReceipt, Expr::value(false))
        .col_expr(Column::TransactionId, none.clone())
        .col_expr(Column::Candidates, none)
        .col_expr(Column::UpdatedAt, Expr::value(at))
        .filter(Column::FileId.eq(file_id))
        .filter(Column::Id.eq(id))
        .filter(Column::State.eq(State::Matched.as_str()))
        .filter(Column::TransactionId.eq(transaction_id))
        .exec(db)
        .await?;
    Ok(done.rows_affected == 1)
}

/// Deletes messages with their text and files. Returns how many went.
pub async fn delete_messages(
    db: &DbConnection,
    file_id: &str,
    ids: &[String],
) -> Result<u32, MailError> {
    let write = begin_write(db).await?;
    let listed = || ids.iter().map(String::as_str);
    let owned: Vec<String> = Entity::find()
        .filter(Column::FileId.eq(file_id))
        .filter(Column::Id.is_in(listed()))
        .all(&write)
        .await?
        .into_iter()
        .map(|row| row.id)
        .collect();
    let owned_ids = || owned.iter().map(String::as_str);
    mail_attachment::Entity::delete_many()
        .filter(mail_attachment::Column::MailId.is_in(owned_ids()))
        .exec(&write)
        .await?;
    mail_content::Entity::delete_many()
        .filter(mail_content::Column::MailId.is_in(owned_ids()))
        .exec(&write)
        .await?;
    let gone = Entity::delete_many()
        .filter(Column::FileId.eq(file_id))
        .filter(Column::Id.is_in(owned_ids()))
        .exec(&write)
        .await?;
    write.commit().await?;
    Ok(u32::try_from(gone.rows_affected).unwrap_or(u32::MAX))
}
