use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};
use fgbudget_actual_queries::{Transaction, transactions_by_ids};
use fgbudget_orm::inbox_item::{self, Kind, STATE_OPEN};
use fgbudget_queries::{InboxPage, find_inbox_item, list_open_inbox_items, page_open_inbox_items};
use fgbudget_writes::{live_file, millis_of};
use sea_orm::ConnectionTrait;

use crate::payload::{CategorizePayload, ReceiptPayload, link_of, read};
use crate::stale::{is_filed, is_settled};
use crate::suggest::Categories;
use crate::view::{Counts, InboxView, Item, ItemKind, ItemPage, ReceiptLineView, ReceiptView};
use crate::{Inbox, InboxError, SuggestionView};

/// The most items one `named` read looks up, as many as one accept takes.
const MAX_NAMED: usize = 200;

impl Inbox {
    /// Every waiting item, newest first. An item whose transaction is gone is left out; the
    /// next maintenance run closes it.
    pub async fn inbox(&self, file_id: &str, at: DateTime<Utc>) -> Result<InboxView, InboxError> {
        let (file, id) = live_file(&self.db, file_id).await?;
        let stored = list_open_inbox_items(&self.db, &file.id).await?;
        let mut lease = self.budgets.read(&id).await;
        let budget = lease.budget(&file, millis_of(at)).await?;
        let mut view = InboxView {
            counts: Counts::default(),
            items: self.items(budget.db(), stored).await?,
        };
        for item in &view.items {
            match item.kind {
                ItemKind::Categorize { .. } => view.counts.categorize += 1,
                ItemKind::Receipt { .. } => view.counts.receipts += 1,
                ItemKind::Duplicate { .. } => view.counts.duplicates += 1,
            }
            view.counts.total += 1;
        }
        Ok(view)
    }

    /// One page of the waiting items. An item whose transaction is gone is left out, so a
    /// page can hold fewer than `limit` items and still name a next one.
    pub async fn page(
        &self,
        file_id: &str,
        at: DateTime<Utc>,
        page: &InboxPage,
    ) -> Result<ItemPage, InboxError> {
        let (file, id) = live_file(&self.db, file_id).await?;
        let mut stored = page_open_inbox_items(&self.db, &file.id, page).await?;
        let limit = usize::try_from(page.limit).unwrap_or(usize::MAX);
        let has_more = stored.len() > limit;
        stored.truncate(limit);
        let last = stored.last().filter(|_| has_more);
        let next = last.map(|row| (row.created_at, row.id.clone()));
        let mut lease = self.budgets.read(&id).await;
        let budget = lease.budget(&file, millis_of(at)).await?;
        Ok(ItemPage {
            items: self.items(budget.db(), stored).await?,
            next,
        })
    }

    /// The named items that still wait, however old: what answering them would touch, as
    /// `accept` looks each up. An unknown or answered id is left out.
    pub async fn named(
        &self,
        file_id: &str,
        item_ids: &[String],
        at: DateTime<Utc>,
    ) -> Result<Vec<Item>, InboxError> {
        if item_ids.len() > MAX_NAMED {
            return Err(InboxError::Invalid("name at most 200 items at a time"));
        }
        let (file, id) = live_file(&self.db, file_id).await?;
        let mut stored = Vec::with_capacity(item_ids.len());
        let mut seen = HashSet::new();
        for item_id in item_ids.iter().filter(|id| seen.insert(id.as_str())) {
            let found = find_inbox_item(&self.db, &file.id, item_id).await?;
            stored.extend(found.filter(|item| item.state == STATE_OPEN));
        }
        let mut lease = self.budgets.read(&id).await;
        let budget = lease.budget(&file, millis_of(at)).await?;
        self.items(budget.db(), stored).await
    }

    /// The stored rows as items. Their transactions are read together, never one by one.
    async fn items<C: ConnectionTrait>(
        &self,
        db: &C,
        stored: Vec<inbox_item::Model>,
    ) -> Result<Vec<Item>, InboxError> {
        let categories = Categories::load(db).await?;
        let mut ids: Vec<String> = Vec::with_capacity(stored.len());
        for row in &stored {
            ids.push(row.transaction_id.clone());
            if Kind::parse(&row.kind) == Some(Kind::Duplicate) {
                ids.push(row.other_id.clone());
            }
        }
        ids.sort_unstable();
        ids.dedup();
        let found = transactions_by_ids(db, &ids).await?;
        let found: HashMap<String, Transaction> =
            found.into_iter().map(|row| (row.id.clone(), row)).collect();
        let mut items = Vec::with_capacity(stored.len());
        for row in stored {
            if let Some(item) = self.item(row, &found, &categories)? {
                items.push(item);
            }
        }
        Ok(items)
    }

    fn item(
        &self,
        row: inbox_item::Model,
        found: &HashMap<String, Transaction>,
        categories: &Categories,
    ) -> Result<Option<Item>, InboxError> {
        let Some(transaction) = found.get(&row.transaction_id) else {
            return Ok(None);
        };
        let kind = match Kind::parse(&row.kind) {
            // Filed in a client since it opened: the next maintenance run closes it.
            Some(Kind::Categorize) if is_filed(transaction) => return Ok(None),
            Some(Kind::Categorize) => ItemKind::Categorize {
                suggestion: self.suggestion(&row, categories)?,
            },
            Some(Kind::Receipt) => ItemKind::Receipt {
                receipt: receipt(read(&row)?, &categories.names),
            },
            Some(Kind::Duplicate) => {
                let link = link_of(&row)?;
                match found.get(&row.other_id) {
                    Some(other) if !is_settled(link, transaction, other) => ItemKind::Duplicate {
                        other: Box::new(other.clone()),
                        entered_by: None,
                        link,
                    },
                    _ => return Ok(None),
                }
            }
            None => return Ok(None),
        };
        Ok(Some(Item {
            id: row.id,
            created_at: row.created_at,
            transaction: transaction.clone(),
            kind,
        }))
    }

    /// The stored suggestion while its category is still one a person sees in the budget.
    fn suggestion(
        &self,
        row: &inbox_item::Model,
        categories: &Categories,
    ) -> Result<Option<SuggestionView>, InboxError> {
        let payload: CategorizePayload = read(row)?;
        let shown = payload
            .suggestion
            .filter(|stored| categories.is_suggestable(&stored.category_id));
        Ok(shown.and_then(|stored| {
            Some(SuggestionView {
                category_name: categories.names.get(&stored.category_id)?.clone(),
                category_id: stored.category_id,
                is_sure: stored.confidence >= self.settings.sure_confidence,
                confidence: stored.confidence,
                reason: stored.reason,
            })
        }))
    }
}

fn receipt(payload: ReceiptPayload, names: &HashMap<String, String>) -> ReceiptView {
    let lines: Vec<ReceiptLineView> = payload
        .lines
        .into_iter()
        .map(|line| {
            let category_name = line
                .category_id
                .as_ref()
                .and_then(|id| names.get(id))
                .cloned();
            ReceiptLineView {
                description: line.description,
                amount: line.amount,
                // A category deleted since the receipt came is no longer offered.
                category_id: line.category_id.filter(|_| category_name.is_some()),
                category_name,
            }
        })
        .collect();
    let total = lines.iter().map(|line| line.amount).sum::<i64>() + payload.extra;
    ReceiptView {
        merchant: payload.merchant,
        reference: payload.reference,
        lines,
        extra: payload.extra,
        total,
    }
}
