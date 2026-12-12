use chrono::{DateTime, Utc};
use fgbudget_categorizer::LineItem;
use fgbudget_merge::{DistinctPairs, Kind as MergeKind};
use fgbudget_orm::inbox_item::Kind;
use fgbudget_queries::{NewInboxItem, open_inbox_item};
use fgbudget_writes::{live_file, millis_of};

use crate::payload::{DuplicatePayload, ReceiptPayload, StoredLine, write};
use crate::suggest::{Categories, label_lines};
use crate::{Inbox, InboxError};

const MAX_PAIRS: usize = 1000;
/// The categorizer's own bound on the lines of one question.
const MAX_LABELED_LINES: usize = 40;

/// A bank transaction and a hand-entered one that may be the same purchase, or with
/// `is_transfer` a bank transaction and one of another account that may be one transfer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplicatePair {
    pub bank_transaction: String,
    pub entered_transaction: String,
    pub is_transfer: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceiptLineFacts {
    pub description: String,
    /// Positive minor units, as the receipt prints it.
    pub amount: i64,
}

/// A receipt that was matched to a transaction, as its inbox item will show it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceiptFacts {
    /// The mail message's id: the same message never opens two items for one transaction.
    pub receipt_id: String,
    pub merchant: String,
    /// The order or receipt number, when it has one.
    pub reference: Option<String>,
    pub lines: Vec<ReceiptLineFacts>,
    /// Positive minor units.
    pub total: i64,
}

impl Inbox {
    /// Opens a `duplicate` item for each pair not reported before. Returns how many opened.
    pub async fn open_duplicates(
        &self,
        file_id: &str,
        pairs: &[DuplicatePair],
        at: DateTime<Utc>,
    ) -> Result<u32, InboxError> {
        if pairs.len() > MAX_PAIRS {
            return Err(InboxError::Invalid(
                "at most 1000 duplicate pairs at a time",
            ));
        }
        let (file, _) = live_file(&self.db, file_id).await?;
        let distinct = DistinctPairs::load(&self.db, &file.id).await?;
        let mut opened = 0;
        for pair in pairs {
            // A person said these two are not one purchase: never asked again.
            if distinct.is_distinct(&pair.bank_transaction, &pair.entered_transaction) {
                continue;
            }
            let link = match pair.is_transfer {
                true => MergeKind::Transfer,
                false => MergeKind::Merge,
            };
            let new = NewInboxItem {
                file_id: file.id.clone(),
                kind: Kind::Duplicate,
                transaction_id: pair.bank_transaction.clone(),
                other_id: pair.entered_transaction.clone(),
                payload: write(&DuplicatePayload::of(link))?,
            };
            if open_inbox_item(&self.db, new, at).await?.is_some() {
                opened += 1;
            }
        }
        Ok(opened)
    }

    /// Opens a `receipt` item on a transaction and says whether it opened; false when this
    /// receipt was offered for this transaction before. The model, when there is one, labels
    /// each line with one of the budget's categories; the amounts are the receipt's own.
    pub async fn open_receipt(
        &self,
        file_id: &str,
        transaction_id: &str,
        receipt: ReceiptFacts,
        at: DateTime<Utc>,
    ) -> Result<bool, InboxError> {
        let new = self
            .prepare_receipt(file_id, transaction_id, receipt, at)
            .await?;
        Ok(open_inbox_item(&self.db, new, at).await?.is_some())
    }

    /// Prepares line labels before the mail transaction claims and files the offer.
    pub async fn prepare_receipt(
        &self,
        file_id: &str,
        transaction_id: &str,
        receipt: ReceiptFacts,
        at: DateTime<Utc>,
    ) -> Result<NewInboxItem, InboxError> {
        let (file, id) = live_file(&self.db, file_id).await?;
        let categories = {
            let mut lease = self.budgets.lock(&id).await;
            let budget = lease.budget(&file, millis_of(at)).await?;
            Categories::load(budget.db()).await?
        };
        let offered = &categories.offered;
        let mut lines: Vec<StoredLine> = receipt
            .lines
            .into_iter()
            .filter(|line| line.amount > 0)
            .map(|line| StoredLine {
                description: line.description,
                amount: line.amount,
                category_id: None,
            })
            .collect();
        if let (Some(categorizer), Some(offered), 1..=MAX_LABELED_LINES) =
            (&self.categorizer, offered, lines.len())
        {
            let question: Vec<LineItem> = lines
                .iter()
                .map(|line| LineItem {
                    text: line.description.clone(),
                    amount_minor: line.amount,
                })
                .collect();
            let retries = self.settings.reply_retries;
            match label_lines(categorizer, offered, &question, retries).await {
                Ok(labeled) if labeled.len() == lines.len() => {
                    // A receipt line is money spent: an income category is no label for it.
                    for (line, label) in lines.iter_mut().zip(labeled) {
                        let spent = -line.amount;
                        let is_fit =
                            |id: &String| offered.is_known(id) && categories.is_fit_for(id, spent);
                        line.category_id = label.category_id.filter(is_fit);
                    }
                }
                Ok(_) => {}
                Err(error) => {
                    tracing::warn!(error = %error, "the categorizer did not label a receipt")
                }
            }
        }
        let listed: i64 = lines.iter().map(|line| line.amount).sum();
        let payload = ReceiptPayload {
            merchant: receipt.merchant,
            reference: receipt.reference,
            extra: (receipt.total - listed).max(0),
            lines,
        };
        let new = NewInboxItem {
            file_id: file.id,
            kind: Kind::Receipt,
            transaction_id: transaction_id.to_owned(),
            other_id: receipt.receipt_id,
            payload: write(&payload)?,
        };
        Ok(new)
    }
}
