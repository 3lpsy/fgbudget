use std::collections::HashMap;

use chrono::{DateTime, Utc};
use fgbudget_actual_queries::{
    Page, Transaction, TransactionFilter, categorized_examples, payee_category_history,
    transactions,
};
use fgbudget_categorizer::Example;
use fgbudget_file_store::FileId;
use fgbudget_orm::file;
use fgbudget_orm::inbox_item::{self, Kind, RESOLUTION_DISMISSED, STATE_OPEN};
use fgbudget_queries::{MAX_FINDING_IDS, inbox_findings};
use fgbudget_writes::millis_of;
use sea_orm::ConnectionTrait;

use crate::payload::{CategorizePayload, StoredSuggestion, read};
use crate::suggest::{Categories, Facts, Names, from_history};
use crate::{Inbox, InboxError};

/// One uncategorized transaction and what the budget's own history says about it.
pub(crate) struct Candidate {
    pub transaction: Transaction,
    /// The item this transaction already has: an open one whose question is not settled, or
    /// an answered one of a transaction that is uncategorized again.
    pub open: Option<inbox_item::Model>,
    pub from_history: Option<StoredSuggestion>,
    pub facts: Option<Facts>,
}

/// What maintenance reads under the lease, before any model is asked.
pub(crate) struct Scan {
    pub categories: Categories,
    pub examples: Vec<Example>,
    pub candidates: Vec<Candidate>,
    pub closed: u32,
}

/// An uncategorized transaction a run may work on, with the item it has.
type Found = (Transaction, Option<inbox_item::Model>);

/// A split is categorized by its parts, which a person made.
fn is_whole(found: &Transaction) -> bool {
    !found.is_parent && !found.is_child
}

impl Inbox {
    pub(crate) async fn scan(
        &self,
        file: &file::Model,
        id: &FileId,
        at: DateTime<Utc>,
    ) -> Result<Scan, InboxError> {
        let mut lease = self.budgets.lock(id).await;
        let budget = lease.budget(file, millis_of(at)).await?;
        let db = budget.db();
        let closed = self.close_stale(db, &file.id, at).await?;
        let categories = Categories::load(db).await?;
        let waiting = self.waiting(db, &file.id).await?;
        let names = Names::load(db).await?;
        let mut candidates = Vec::with_capacity(waiting.len());
        for (found, open) in waiting {
            let history = match &found.payee {
                Some(payee) => {
                    payee_category_history(db, payee, u64::from(self.settings.history_window))
                        .await?
                }
                None => Vec::new(),
            };
            let facts = names.facts(&found);
            candidates.push(Candidate {
                // A category hidden since the payee was last filed is not offered again.
                from_history: from_history(&history, &categories.names, &self.settings)
                    .filter(|suggestion| categories.is_suggestable(&suggestion.category_id)),
                transaction: found,
                open,
                facts,
            });
        }
        let examples = if self.categorizer.is_some() && !candidates.is_empty() {
            categorized_examples(db, u64::from(self.settings.examples))
                .await?
                .into_iter()
                .map(|(payee, category_id)| Example { payee, category_id })
                .collect()
        } else {
            Vec::new()
        };
        Ok(Scan {
            categories,
            examples,
            candidates,
            closed,
        })
    }

    /// The uncategorized transactions this run works on, newest first and `max_per_run` at
    /// most. A transaction whose open item is settled is passed over, so the ones behind it
    /// are reached; one with no open item comes before one whose question is asked again,
    /// so a model that keeps failing cannot hold the others back.
    async fn waiting<C: ConnectionTrait>(
        &self,
        db: &C,
        file_id: &str,
    ) -> Result<Vec<Found>, InboxError> {
        let most = usize::try_from(self.settings.max_per_run).unwrap_or(usize::MAX);
        let filter = TransactionFilter {
            uncategorized: true,
            ..TransactionFilter::default()
        };
        let (mut unopened, mut asked_again): (Vec<Found>, Vec<Found>) = (Vec::new(), Vec::new());
        let mut after = None;
        loop {
            let page = Page {
                limit: u32::try_from(MAX_FINDING_IDS).unwrap_or(u32::MAX),
                after,
            };
            let listed = transactions(db, &filter, &page).await?;
            let whole = listed.transactions.iter().filter(|found| is_whole(found));
            let ids: Vec<String> = whole.map(|found| found.id.clone()).collect();
            let mut items: HashMap<String, inbox_item::Model> =
                inbox_findings(&self.db, file_id, Kind::Categorize, &ids)
                    .await?
                    .into_iter()
                    .map(|item| (item.transaction_id.clone(), item))
                    .collect();
            for found in listed.transactions.into_iter().filter(is_whole) {
                match items.remove(&found.id) {
                    None => unopened.push((found, None)),
                    // A person closed the question without an answer: it is not asked again.
                    Some(item) if item.resolution.as_deref() == Some(RESOLUTION_DISMISSED) => {}
                    // Answered once, and without a category again: someone took it off, or
                    // the category was deleted. The question is asked again.
                    Some(item) if item.state != STATE_OPEN => unopened.push((found, Some(item))),
                    Some(item) if asked_again.len() < most && self.is_asked_again(&item)? => {
                        asked_again.push((found, Some(item)));
                    }
                    Some(_) => {}
                }
            }
            after = listed.next;
            if unopened.len() >= most || after.is_none() {
                break;
            }
        }
        unopened.truncate(most);
        asked_again.truncate(most - unopened.len());
        unopened.extend(asked_again);
        Ok(unopened)
    }

    /// An open item whose question is not settled, while there is a model to ask again.
    fn is_asked_again(&self, item: &inbox_item::Model) -> Result<bool, InboxError> {
        if item.state != STATE_OPEN || self.categorizer.is_none() {
            return Ok(false);
        }
        Ok(!read::<CategorizePayload>(item)?.is_settled)
    }
}
