use chrono::{DateTime, Utc};
use fgbudget_actual_queries::{Transaction, transaction};
use fgbudget_changes::{
    Now, SplitPart, TransactionEdit, edit_transaction, new_id, split_transaction,
};
use fgbudget_mail::set_match_aside;
use fgbudget_orm::inbox_item::{self, Kind, STATE_OPEN};
use fgbudget_queries::{find_inbox_item, resolve_inbox_item};
use fgbudget_sync_core::Change;
use fgbudget_writes::{apply_changes, live_file};
use sea_orm::ConnectionTrait;

use super::answer::{Resolution, SplitInput};
use super::duplicate::{keep_both, merge};
use super::rule::always_rule;
use crate::stale::is_filed;
use crate::{Inbox, InboxError};

const MAX_SPLITS: usize = 100;

pub(crate) async fn set_category<C: ConnectionTrait>(
    db: &C,
    now: Now,
    about: &Transaction,
    category: &str,
) -> Result<Vec<Change>, InboxError> {
    if about.is_parent {
        return Err(InboxError::Invalid("a split is categorized by its parts"));
    }
    let edit = TransactionEdit {
        category: Some(Some(category.to_owned())),
        ..TransactionEdit::default()
    };
    Ok(edit_transaction(db, now, &about.id, &edit).await?)
}

async fn split<C: ConnectionTrait>(
    db: &C,
    now: Now,
    about: &Transaction,
    splits: &[SplitInput],
) -> Result<Vec<Change>, InboxError> {
    if splits.is_empty() || splits.len() > MAX_SPLITS {
        return Err(InboxError::Invalid("a split has 1 to 100 parts"));
    }
    let total = splits
        .iter()
        .try_fold(0_i64, |total, part| total.checked_add(part.amount));
    if total != Some(about.amount) {
        return Err(InboxError::Invalid(
            "the parts must add up to the transaction's amount",
        ));
    }
    let parts: Vec<SplitPart> = splits
        .iter()
        .map(|part| SplitPart {
            id: new_id(),
            amount: part.amount,
            payee: None,
            category: part.category_id.clone(),
            notes: part.notes.clone().filter(|notes| !notes.is_empty()),
        })
        .collect();
    Ok(split_transaction(db, now, &about.id, &parts).await?)
}

/// What an answer changes in the budget. `about` is none when the transaction is gone.
pub(super) async fn changes<C: ConnectionTrait>(
    db: &C,
    now: Now,
    item: &inbox_item::Model,
    about: Option<Transaction>,
    resolution: &Resolution,
) -> Result<Vec<Change>, InboxError> {
    let kind = Kind::parse(&item.kind).ok_or(InboxError::Payload)?;
    let found = || about.as_ref().ok_or(InboxError::NotFound("transaction"));
    match (kind, resolution) {
        (
            Kind::Categorize,
            Resolution::Categorize {
                category_id,
                always,
            },
        ) => {
            let about = found()?;
            let mut changes = set_category(db, now, about, category_id).await?;
            if *always {
                changes.extend(always_rule(db, about, category_id).await?.0);
            }
            Ok(changes)
        }
        (Kind::Receipt, Resolution::SplitByReceipt { splits }) => {
            split(db, now, found()?, splits).await
        }
        (
            Kind::Receipt,
            Resolution::KeepWhole {
                category_id: Some(category),
            },
        ) => set_category(db, now, found()?, category).await,
        (
            Kind::Receipt,
            Resolution::KeepWhole { category_id: None } | Resolution::RejectReceipt,
        )
        | (Kind::Duplicate, Resolution::KeepBoth) => Ok(Vec::new()),
        // A merge is made before this, through the merge path.
        (Kind::Duplicate, Resolution::Merge) => Err(InboxError::Mismatch),
        _ => Err(InboxError::Mismatch),
    }
}

impl Inbox {
    /// Answers one open item of a file: the budget is changed through the one write path,
    /// then the item is marked answered, both under the file's lease. An item already
    /// answered is not found, so an answer sent twice changes nothing the second time. A
    /// `categorize` item whose transaction was filed elsewhere meanwhile is closed, not found.
    pub async fn resolve(
        &self,
        file_id: &str,
        item_id: &str,
        resolution: Resolution,
        at: DateTime<Utc>,
    ) -> Result<(), InboxError> {
        let (file, id) = live_file(&self.db, file_id).await?;
        let now = self.now(at)?;
        let mut lease = self.budgets.lock(&id).await;
        let item = find_inbox_item(&self.db, &file.id, item_id)
            .await?
            .filter(|item| item.state == STATE_OPEN)
            .ok_or(InboxError::NotFound("inbox item"))?;
        let kind = Kind::parse(&item.kind);
        if kind == Some(Kind::Duplicate) && matches!(resolution, Resolution::Merge) {
            let limits = &self.settings.merge;
            merge(&mut lease, &file, (now, at), &item, limits).await?;
            resolve_inbox_item(&self.db, item, resolution.word(), at).await?;
            return Ok(());
        }
        if kind == Some(Kind::Duplicate) && matches!(resolution, Resolution::KeepBoth) {
            keep_both(&self.db, &item, at).await?;
        }
        let budget = lease.budget(&file, now.millis).await?;
        let about = transaction(budget.db(), &item.transaction_id).await?;
        // Filed in a client since the item opened: that choice stands, and the item is done.
        let is_categorize = Kind::parse(&item.kind) == Some(Kind::Categorize);
        if is_categorize && about.as_ref().is_some_and(is_filed) {
            resolve_inbox_item(&self.db, item, "stale", at).await?;
            return Err(InboxError::NotFound("inbox item"));
        }
        let changes = changes(budget.db(), now, &item, about, &resolution).await?;
        apply_changes(&mut lease, &file, &changes, now.millis).await?;
        // A receipt is a message: one matched to this transaction waits for a person again.
        if matches!(resolution, Resolution::RejectReceipt) {
            let message = (file.id.as_str(), item.other_id.as_str());
            set_match_aside(&self.db, message, &item.transaction_id, at).await?;
        }
        resolve_inbox_item(&self.db, item, resolution.word(), at).await?;
        Ok(())
    }
}
