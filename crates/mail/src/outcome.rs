use chrono::{DateTime, Utc};
use fgbudget_mail_read::Reading;
use fgbudget_orm::mail_message::{Column, Entity};
use sea_orm::sea_query::Expr;
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter};

use crate::message::lines_json;
use crate::{Choice, IgnoredBy, MailError, Reason, State};

/// Where the pipeline left a message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The model was out of reach; `attempts` counts the failed readings so far.
    Pending {
        attempts: u32,
    },
    Matched {
        transaction_id: String,
    },
    Created {
        transaction_id: String,
    },
    Attention {
        reason: Reason,
        candidates: Vec<String>,
        attempts: u32,
    },
    Ignored {
        by: IgnoredBy,
    },
}

/// What the pipeline read and decided for one message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settled<'a> {
    pub reading: &'a Reading,
    pub choice: &'a Choice,
    pub rule_id: Option<&'a str>,
    pub outcome: Outcome,
    pub pending_proposal: bool,
}

fn text(value: Option<String>) -> Expr {
    Expr::value(value)
}

/// Writes what became of a message, unless a person or another run changed it since
/// `seen`: false then, and nothing was written.
pub async fn settle<C: ConnectionTrait>(
    db: &C,
    (file_id, id, seen): (&str, &str, DateTime<Utc>),
    settled: Settled<'_>,
    at: DateTime<Utc>,
) -> Result<bool, MailError> {
    let reading = settled.reading;
    let (state, reason, ignored_by, transaction, candidates, attempts) = match settled.outcome {
        Outcome::Pending { attempts } => (State::Pending, None, None, None, Vec::new(), attempts),
        Outcome::Matched { transaction_id } => (
            State::Matched,
            None,
            None,
            Some(transaction_id),
            Vec::new(),
            0,
        ),
        Outcome::Created { transaction_id } => (
            State::Created,
            None,
            None,
            Some(transaction_id),
            Vec::new(),
            0,
        ),
        Outcome::Attention {
            reason,
            candidates,
            attempts,
        } => (
            State::Attention,
            Some(reason),
            None,
            None,
            candidates,
            attempts,
        ),
        Outcome::Ignored { by } => (State::Ignored, None, Some(by), None, Vec::new(), 0),
    };
    let candidates = (!candidates.is_empty())
        .then(|| serde_json::to_string(&candidates))
        .transpose()
        .map_err(|_| MailError::Stored("candidates"))?;
    let source = |by: Option<fgbudget_mail_read::Source>| text(by.map(|by| by.as_str().to_owned()));
    let receipt = transaction.is_some() && reading.is_itemized();
    let updated = Entity::update_many()
        .col_expr(
            Column::PendingProposal,
            Expr::value(settled.pending_proposal),
        )
        .col_expr(Column::PendingReceipt, Expr::value(receipt))
        .col_expr(Column::State, Expr::value(state.as_str()))
        .col_expr(
            Column::Reason,
            text(reason.map(|reason| reason.as_str().to_owned())),
        )
        .col_expr(
            Column::IgnoredBy,
            text(ignored_by.map(|by| by.as_str().to_owned())),
        )
        .col_expr(
            Column::Merchant,
            text(reading.merchant.as_ref().map(|found| found.value.clone())),
        )
        .col_expr(
            Column::MerchantBy,
            source(reading.merchant.as_ref().map(|found| found.by)),
        )
        .col_expr(
            Column::Amount,
            Expr::value(reading.amount.as_ref().map(|found| found.value)),
        )
        .col_expr(
            Column::AmountBy,
            source(reading.amount.as_ref().map(|found| found.by)),
        )
        .col_expr(
            Column::Date,
            text(
                reading
                    .date
                    .as_ref()
                    .map(|found| found.value.format("%Y-%m-%d").to_string()),
            ),
        )
        .col_expr(
            Column::DateBy,
            source(reading.date.as_ref().map(|found| found.by)),
        )
        .col_expr(
            Column::OrderNumber,
            text(
                reading
                    .order_number
                    .as_ref()
                    .map(|found| found.value.clone()),
            ),
        )
        .col_expr(Column::Lines, text(lines_json(&reading.lines)?))
        .col_expr(Column::Extra, Expr::value(reading.extra))
        .col_expr(Column::PayeeId, text(settled.choice.payee_id.clone()))
        .col_expr(Column::CategoryId, text(settled.choice.category_id.clone()))
        .col_expr(Column::AccountId, text(settled.choice.account_id.clone()))
        .col_expr(Column::RuleId, text(settled.rule_id.map(str::to_owned)))
        .col_expr(Column::TransactionId, text(transaction))
        .col_expr(Column::Candidates, text(candidates))
        .col_expr(
            Column::Attempts,
            Expr::value(i32::try_from(attempts).unwrap_or(i32::MAX)),
        )
        .col_expr(Column::UpdatedAt, Expr::value(at))
        .filter(Column::FileId.eq(file_id))
        .filter(Column::Id.eq(id))
        .filter(Column::UpdatedAt.eq(seen))
        .exec(db)
        .await?;
    Ok(updated.rows_affected == 1)
}

/// Ties the proposal a message made to it.
pub async fn set_proposal<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    id: &str,
    proposal_id: &str,
    at: DateTime<Utc>,
) -> Result<(), MailError> {
    Entity::update_many()
        .col_expr(Column::ProposalId, Expr::value(proposal_id))
        .col_expr(Column::UpdatedAt, Expr::value(at))
        .filter(Column::FileId.eq(file_id))
        .filter(Column::Id.eq(id))
        .exec(db)
        .await?;
    Ok(())
}
