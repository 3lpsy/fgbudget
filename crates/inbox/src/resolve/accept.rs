use std::collections::HashSet;

use chrono::{DateTime, Utc};
use fgbudget_actual_queries::transaction;
use fgbudget_orm::inbox_item::{self, Kind, STATE_OPEN};
use fgbudget_queries::{find_inbox_item, resolve_inbox_item};
use fgbudget_writes::{apply_changes, live_file};

use super::answer::Resolution;
use super::run::changes;
use crate::payload::{CategorizePayload, read};
use crate::stale::is_filed;
use crate::suggest::Categories;
use crate::{Inbox, InboxError};

const MAX_ACCEPTED: usize = 200;

impl Inbox {
    /// Accepts the suggestion of each named item that has a sure one, and says how many it
    /// took. An item of another kind, without a sure suggestion, already answered or whose
    /// category is gone is skipped, as `POST /api/v1/inbox/accept` promises. The budget takes
    /// every accepted category in one write, under one hold of the file's lease.
    pub async fn accept(
        &self,
        file_id: &str,
        item_ids: &[String],
        at: DateTime<Utc>,
    ) -> Result<u32, InboxError> {
        if item_ids.len() > MAX_ACCEPTED {
            return Err(InboxError::Invalid("accept at most 200 items at a time"));
        }
        let (file, id) = live_file(&self.db, file_id).await?;
        let now = self.now(at)?;
        let mut lease = self.budgets.lock(&id).await;
        let budget = lease.budget(&file, now.millis).await?;
        let categories = Categories::load(budget.db()).await?;
        let (mut taken, mut written) = (Vec::new(), Vec::new());
        // An id named twice is one item.
        let mut seen = HashSet::new();
        for item_id in item_ids.iter().filter(|id| seen.insert(id.as_str())) {
            let Some(item) = find_inbox_item(&self.db, &file.id, item_id).await? else {
                continue;
            };
            if item.state != STATE_OPEN || Kind::parse(&item.kind) != Some(Kind::Categorize) {
                continue;
            }
            let Some(category_id) = self.sure_category(&item, &categories)? else {
                continue;
            };
            let resolution = Resolution::Categorize {
                category_id,
                always: false,
            };
            let about = transaction(budget.db(), &item.transaction_id).await?;
            // Filed in a client since the item opened: that choice stands.
            if about.as_ref().is_some_and(is_filed) {
                resolve_inbox_item(&self.db, item, "stale", at).await?;
                continue;
            }
            match changes(budget.db(), now, &item, about, &resolution).await {
                Ok(found) => {
                    written.extend(found);
                    taken.push((item, resolution.word()));
                }
                Err(InboxError::Invalid(_) | InboxError::NotFound(_) | InboxError::Mismatch) => {}
                Err(error) => return Err(error),
            }
        }
        apply_changes(&mut lease, &file, &written, now.millis).await?;
        let mut accepted = 0;
        for (item, word) in taken {
            if resolve_inbox_item(&self.db, item, word, at).await? {
                accepted += 1;
            }
        }
        Ok(accepted)
    }
}

impl Inbox {
    /// The category of a `categorize` item's sure suggestion, or none: a suggestion stored
    /// before its category was hidden is a person's to take.
    pub(crate) fn sure_category(
        &self,
        item: &inbox_item::Model,
        categories: &Categories,
    ) -> Result<Option<String>, InboxError> {
        let payload: CategorizePayload = read(item)?;
        let sure = payload.suggestion.filter(|suggestion| {
            suggestion.confidence >= self.settings.sure_confidence
                && categories.is_suggestable(&suggestion.category_id)
        });
        Ok(sure.map(|suggestion| suggestion.category_id))
    }
}
