use chrono::{DateTime, Utc};
use fgbudget_orm::mail_message::{Column, Entity};
use sea_orm::{
    ColumnTrait, Condition, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder, QuerySelect,
    sea_query::Expr,
};

use crate::{MailError, State};

/// A matched transaction whose category a rule would change: a person decides, through a
/// proposal the server files for the message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProposalWish {
    pub file_id: String,
    pub mail_id: String,
    pub transaction_id: String,
    pub category_id: String,
}

/// A message tied to a transaction whose lines add up to it: the server offers the split by
/// its lines as a `receipt` inbox item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceiptWish {
    pub file_id: String,
    pub mail_id: String,
    pub transaction_id: String,
}

/// What mail asks the server to file for a person, outside the pipeline's lock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wish {
    Proposal(ProposalWish),
    Receipt(ReceiptWish),
}

impl Wish {
    pub fn key(&self) -> (&str, &str, &str) {
        match self {
            Self::Proposal(w) => (&w.file_id, &w.mail_id, &w.transaction_id),
            Self::Receipt(w) => (&w.file_id, &w.mail_id, &w.transaction_id),
        }
    }

    /// Claim inside the write transaction that stores the effect. A rollback leaves it pending.
    pub async fn claim(
        &self,
        db: &impl ConnectionTrait,
        seen: DateTime<Utc>,
    ) -> Result<bool, MailError> {
        let (file, mail, transaction) = self.key();
        let column = match self {
            Self::Proposal(_) => Column::PendingProposal,
            Self::Receipt(_) => Column::PendingReceipt,
        };
        let mut update = Entity::update_many()
            .col_expr(column, Expr::value(false))
            .filter(column.eq(true))
            .filter(Column::FileId.eq(file))
            .filter(Column::Id.eq(mail))
            .filter(Column::TransactionId.eq(transaction))
            .filter(Column::UpdatedAt.eq(seen))
            .filter(Column::State.is_in([State::Matched.as_str(), State::Created.as_str()]));
        if let Self::Proposal(w) = self {
            update = update
                .filter(Column::CategoryId.eq(w.category_id.as_str()))
                .filter(Column::ProposalId.is_null());
        }
        Ok(update.exec(db).await?.rows_affected == 1)
    }
}

/// One keyset page of pending work, so a temporarily unfileable message cannot starve others.
pub async fn pending_wishes(
    db: &impl ConnectionTrait,
    after: &str,
) -> Result<Vec<Wish>, MailError> {
    let rows = Entity::find()
        .select_only()
        .columns([
            Column::Id,
            Column::FileId,
            Column::TransactionId,
            Column::CategoryId,
            Column::PendingProposal,
            Column::PendingReceipt,
        ])
        .filter(
            Condition::any()
                .add(Column::PendingProposal.eq(true))
                .add(Column::PendingReceipt.eq(true)),
        )
        .filter(Column::Id.gt(after))
        .order_by_asc(Column::Id)
        .limit(64)
        .into_tuple::<(String, String, String, Option<String>, bool, bool)>()
        .all(db)
        .await?;
    let mut wishes = Vec::new();
    for (mail_id, file_id, transaction_id, category, proposal, receipt) in rows {
        if proposal && let Some(category_id) = category {
            wishes.push(Wish::Proposal(ProposalWish {
                file_id: file_id.clone(),
                mail_id: mail_id.clone(),
                transaction_id: transaction_id.clone(),
                category_id,
            }));
        }
        if receipt {
            wishes.push(Wish::Receipt(ReceiptWish {
                file_id,
                mail_id,
                transaction_id,
            }));
        }
    }
    Ok(wishes)
}
