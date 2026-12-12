use chrono::{DateTime, Utc};
use fgbudget_actual_queries::{Transaction, transaction};
use fgbudget_changes::{TransactionEdit, edit_transaction};
use fgbudget_file_store::FileId;
use fgbudget_orm::file;
use fgbudget_orm::inbox_item::{self, Kind, STATE_OPEN};
use fgbudget_queries::{
    NewInboxItem, find_inbox_item, open_inbox_item, reopen_inbox_item, resolve_inbox_item,
    set_inbox_payload,
};
use fgbudget_writes::apply_changes;

use crate::payload::{CategorizePayload, write};
use crate::suggest::Categories;
use crate::{Inbox, InboxError};

impl Inbox {
    /// Stores what was found for one transaction: applied without asking when the settings
    /// allow it and the confidence is high enough, else an item for a person. `Some(true)`
    /// applied, `Some(false)` opened, `None` when someone else got there first.
    pub(crate) async fn place(
        &self,
        file: &file::Model,
        id: &FileId,
        about: &Transaction,
        open: Option<inbox_item::Model>,
        payload: &CategorizePayload,
        at: DateTime<Utc>,
    ) -> Result<Option<bool>, InboxError> {
        let stored = write(payload)?;
        let was_open = open.as_ref().is_some_and(|item| item.state == STATE_OPEN);
        let item = match open {
            Some(item) if was_open => Some(set_inbox_payload(&self.db, item, stored).await?),
            Some(item) => Some(reopen_inbox_item(&self.db, item, stored, at).await?),
            None => {
                let new = NewInboxItem {
                    file_id: file.id.clone(),
                    kind: Kind::Categorize,
                    transaction_id: about.id.clone(),
                    other_id: String::new(),
                    payload: stored,
                };
                open_inbox_item(&self.db, new, at).await?
            }
        };
        let Some(item) = item else {
            return Ok(None);
        };
        let sure = payload.suggestion.as_ref().filter(|suggestion| {
            self.settings.auto_apply && suggestion.confidence >= self.settings.auto_confidence
        });
        let Some(suggestion) = sure else {
            return Ok((!was_open).then_some(false));
        };
        let now = self.now(at)?;
        let mut lease = self.budgets.lock(id).await;
        // A person may have answered the item while the model was asked; answers take the
        // lease, so what is read here stands.
        let answered = find_inbox_item(&self.db, &file.id, &item.id).await?;
        if answered.is_none_or(|answered| answered.state != STATE_OPEN) {
            return Ok(None);
        }
        let budget = lease.budget(file, now.millis).await?;
        let current = transaction(budget.db(), &about.id).await?;
        if current.is_none_or(|current| current.category.is_some() || current.is_parent) {
            return Ok((!was_open).then_some(false));
        }
        // The model was asked without the lease: the category may be hidden or gone by now,
        // and then the item waits for a person instead.
        let categories = Categories::load(budget.db()).await?;
        if !categories.is_suggestable(&suggestion.category_id) {
            return Ok((!was_open).then_some(false));
        }
        let edit = TransactionEdit {
            category: Some(Some(suggestion.category_id.clone())),
            ..TransactionEdit::default()
        };
        let changes = edit_transaction(budget.db(), now, &about.id, &edit).await?;
        apply_changes(&mut lease, file, &changes, now.millis).await?;
        resolve_inbox_item(&self.db, item, "auto", at).await?;
        Ok(Some(true))
    }
}
