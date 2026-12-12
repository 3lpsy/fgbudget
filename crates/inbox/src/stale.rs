use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};
use fgbudget_actual_queries::{Transaction, transactions_by_ids};
use fgbudget_merge::Kind as MergeKind;
use fgbudget_orm::inbox_item::{self, Kind};
use fgbudget_queries::{
    InboxPage, page_open_inbox_items, resolve_inbox_findings, resolve_inbox_item,
};
use sea_orm::ConnectionTrait;

use crate::payload::link_of;
use crate::{Inbox, InboxError};

/// How many open items one read holds.
const ITEMS_PER_READ: usize = 250;

/// How many transactions one read names.
const IDS_PER_READ: usize = 500;

/// The live transactions the open items are about, duplicates' other halves included, read
/// a few hundred at a time and not one by one.
async fn about<C: ConnectionTrait>(
    db: &C,
    items: &[inbox_item::Model],
) -> Result<HashMap<String, Transaction>, InboxError> {
    let mut ids = HashSet::new();
    for item in items {
        ids.insert(item.transaction_id.clone());
        if Kind::parse(&item.kind) == Some(Kind::Duplicate) {
            ids.insert(item.other_id.clone());
        }
    }
    let ids: Vec<String> = ids.into_iter().collect();
    let mut found = HashMap::with_capacity(ids.len());
    for ids in ids.chunks(IDS_PER_READ) {
        for transaction in transactions_by_ids(db, ids).await? {
            found.insert(transaction.id.clone(), transaction);
        }
    }
    Ok(found)
}
/// Whether a `categorize` item's question was answered outside the inbox: its transaction
/// was filed under a category, or split, since the item opened.
pub(crate) fn is_filed(about: &Transaction) -> bool {
    about.category.is_some() || about.is_parent
}

/// Whether the bank has brought the entered half of a possible duplicate a row of its own
/// since: a booked row was merged into it, so the pair is two purchases, not one.
pub(crate) fn is_confirmed(entered: &Transaction) -> bool {
    entered.imported_id.is_some() && entered.cleared
}

/// Whether a `duplicate` item's question is settled: the bank confirmed the entered half as
/// a purchase of its own, or, of a proposed transfer, either row is a transfer or split now.
pub(crate) fn is_settled(link: MergeKind, about: &Transaction, other: &Transaction) -> bool {
    let is_taken = |row: &Transaction| row.transfer_id.is_some() || row.is_parent;
    match link {
        MergeKind::Merge => is_confirmed(other),
        MergeKind::Transfer => is_taken(about) || is_taken(other),
    }
}

impl Inbox {
    /// Closes the open items that no longer apply: the transaction is gone, was categorized
    /// or split elsewhere, or the other half of a possible duplicate is gone, was confirmed
    /// by the bank as a purchase of its own, or became a transfer some other way.
    pub(crate) async fn close_stale<C: ConnectionTrait>(
        &self,
        db: &C,
        file_id: &str,
        at: DateTime<Utc>,
    ) -> Result<u32, InboxError> {
        let mut closed = 0;
        let mut after = None;
        // Every open item, a page at a time: closing one does not move the ones after it.
        loop {
            let page = InboxPage {
                kind: None,
                after,
                limit: u32::try_from(ITEMS_PER_READ).unwrap_or(u32::MAX),
            };
            let mut items = page_open_inbox_items(&self.db, file_id, &page).await?;
            let has_more = items.len() > ITEMS_PER_READ;
            items.truncate(ITEMS_PER_READ);
            after = items.last().map(|row| (row.created_at, row.id.clone()));
            closed += self.close_stale_among(db, items, at).await?;
            if !has_more {
                return Ok(closed);
            }
        }
    }

    async fn close_stale_among<C: ConnectionTrait>(
        &self,
        db: &C,
        items: Vec<inbox_item::Model>,
        at: DateTime<Utc>,
    ) -> Result<u32, InboxError> {
        let live = about(db, &items).await?;
        let mut closed = 0;
        for item in items {
            let kind = Kind::parse(&item.kind);
            let is_stale = match (live.get(&item.transaction_id), kind) {
                (None, _) | (_, None) => true,
                (Some(found), Some(Kind::Categorize)) => is_filed(found),
                (Some(found), Some(Kind::Duplicate)) => {
                    let link = link_of(&item)?;
                    let other = live.get(&item.other_id);
                    other.is_none_or(|other| is_settled(link, found, other))
                }
                (Some(_), Some(Kind::Receipt)) => false,
            };
            if !is_stale {
                continue;
            }
            if resolve_inbox_item(&self.db, item, "stale", at).await? {
                closed += 1;
            }
        }
        Ok(closed)
    }
}

impl Inbox {
    /// Closes the open `categorize` items of transactions that were just filed outside the
    /// inbox, as the next maintenance run would, and says how many. It touches the server's
    /// database only, so a caller may hold the file's lease.
    pub async fn close_filed(
        &self,
        file_id: &str,
        transaction_ids: &[String],
        at: DateTime<Utc>,
    ) -> Result<u64, InboxError> {
        let kind = Kind::Categorize;
        let closed = resolve_inbox_findings(&self.db, file_id, kind, transaction_ids, "stale", at);
        Ok(closed.await?)
    }
}
