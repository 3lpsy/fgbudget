use chrono::{DateTime, Utc};
use fgbudget_actual_queries::transaction;
use fgbudget_changes::Now;
use fgbudget_merge::{
    Kind, Limits, MergedBy, link_transfer, merge_transactions, remember_not_duplicate,
};
use fgbudget_open_budgets::Lease;
use fgbudget_orm::{DbConnection, file, inbox_item};

use crate::InboxError;
use crate::payload::link_of;
use crate::stale::is_settled;

/// Merges a possible duplicate through the one merge path: the bank's transaction is kept
/// and the entered one absorbed, by the policy every merge follows, and it is recorded so it
/// can be split apart. A proposed transfer is linked instead, by the same path's rules and
/// `limits`. With either one already gone there is nothing to do.
pub(crate) async fn merge(
    lease: &mut Lease<'_>,
    file: &file::Model,
    (now, at): (Now, DateTime<Utc>),
    item: &inbox_item::Model,
    limits: &Limits,
) -> Result<(), InboxError> {
    let link = link_of(item)?;
    {
        let budget = lease.budget(file, now.millis).await?;
        let Some(about) = transaction(budget.db(), &item.transaction_id).await? else {
            return Err(InboxError::NotFound("transaction"));
        };
        let Some(other) = transaction(budget.db(), &item.other_id).await? else {
            return Ok(());
        };
        // The bank brought the entered one a row of its own since: two purchases, no merge.
        // Of a proposed transfer, one of the two became a transfer some other way.
        if is_settled(link, &about, &other) {
            return Err(InboxError::NotFound("inbox item"));
        }
    }
    let pair = (item.transaction_id.as_str(), item.other_id.as_str());
    let by = MergedBy::Inbox;
    match link {
        Kind::Merge => merge_transactions(lease, file, now, at, pair, &by).await?,
        Kind::Transfer => link_transfer(lease, file, (now, at), pair, &by, limits).await?,
    };
    Ok(())
}

/// "Not a duplicate" is remembered: no later sync opens an item for the pair again, and it
/// is not offered as a merge candidate.
pub(crate) async fn keep_both(
    db: &DbConnection,
    item: &inbox_item::Model,
    at: DateTime<Utc>,
) -> Result<(), InboxError> {
    let (bank, entered) = (item.transaction_id.as_str(), item.other_id.as_str());
    Ok(remember_not_duplicate(db, &item.file_id, bank, entered, at).await?)
}
