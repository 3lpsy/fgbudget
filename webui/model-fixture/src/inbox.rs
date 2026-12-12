//! Answers to inbox items.
use async_trait::async_trait;

use crate::backend::FixtureBackend;
use crate::state::{InboxRowKind, Outcome, State};
use fgbudget_webui_model::{
    Accepted, BackendError, Confidence, Inbox, InboxApi, InboxBulkAction, InboxBulkDone,
    InboxBulkInput, InboxCounts, InboxRescanDone, InboxRescanSkip, InboxRescanSkipReason,
    InboxRules, Resolution,
};

impl State {
    fn set_category(&mut self, transaction_id: &str, category_id: Option<String>) -> Outcome {
        if let Some(category) = &category_id {
            self.ensure_category(category)?;
        }
        let row = self
            .transactions
            .iter_mut()
            .find(|row| row.id == transaction_id)
            .ok_or(BackendError::NotFound)?;
        row.category_id = category_id;
        row.splits.clear();
        Ok(())
    }

    pub fn resolve_inbox(&mut self, id: &str, resolution: Resolution) -> Outcome<InboxCounts> {
        self.answer_item(id, resolution)?;
        Ok(self.inbox_view().counts)
    }

    /// Answers one item and says what an "always" answer did to the rules.
    pub(super) fn answer_item(&mut self, id: &str, resolution: Resolution) -> Outcome<InboxRules> {
        let index = self
            .inbox
            .iter()
            .position(|row| row.id == id)
            .ok_or(BackendError::NotFound)?;
        let transaction_id = self.inbox[index].transaction_id.clone();
        let mismatch = || BackendError::invalid("That answer does not fit this item");
        let mut rules = InboxRules::default();
        match (&self.inbox[index].kind, resolution) {
            (
                InboxRowKind::Categorize(_),
                Resolution::Categorize {
                    category_id,
                    always,
                },
            ) => {
                self.set_category(&transaction_id, Some(category_id.clone()))?;
                if always && let Some(payee) = self.payee_of(&transaction_id) {
                    rules = self.always_rule(&payee, &category_id);
                }
            }
            (InboxRowKind::Receipt(_), Resolution::SplitByReceipt { splits }) => {
                for split in &splits {
                    if let Some(category) = &split.category_id {
                        self.ensure_category(category)?;
                    }
                }
                let row = self
                    .transactions
                    .iter_mut()
                    .find(|row| row.id == transaction_id)
                    .ok_or(BackendError::NotFound)?;
                let parts: Vec<i64> = splits.iter().map(|split| split.amount).collect();
                if !fgbudget_webui_money::is_balanced(row.amount, &parts) {
                    return Err(BackendError::invalid(
                        "The split does not add up to the charge",
                    ));
                }
                row.category_id = None;
                row.splits = splits;
            }
            (InboxRowKind::Receipt(_), Resolution::KeepWhole { category_id }) => {
                self.set_category(&transaction_id, category_id)?;
            }
            (InboxRowKind::Receipt(_), Resolution::RejectReceipt) => {}
            (InboxRowKind::Duplicate { other_id, .. }, Resolution::KeepBoth) => {
                let other_id = other_id.clone();
                self.merges.keep_apart(&transaction_id, &other_id);
            }
            (InboxRowKind::Duplicate { other_id, .. }, Resolution::Merge) => {
                let other_id = other_id.clone();
                self.merge_pair(&transaction_id, &other_id)?;
            }
            _ => return Err(mismatch()),
        }
        self.inbox.remove(index);
        Ok(rules)
    }

    fn payee_of(&self, transaction_id: &str) -> Option<String> {
        let row = self
            .transactions
            .iter()
            .find(|row| row.id == transaction_id)?;
        row.payee_id.clone()
    }

    /// Refuses, before anything changes, an "always" answer that gives one payee two
    /// categories: its rule could keep only one.
    pub(super) fn ensure_one_category(&self, input: &InboxBulkInput) -> Outcome {
        if input.action != (InboxBulkAction::Accept { always: true }) {
            return Ok(());
        }
        let mut given: Vec<(String, &str)> = Vec::new();
        for item in self
            .inbox
            .iter()
            .filter(|item| input.ids.contains(&item.id))
        {
            let InboxRowKind::Categorize(Some(sure)) = &item.kind else {
                continue;
            };
            let payee = self.payee_of(&item.transaction_id);
            let Some(payee) = payee.filter(|_| sure.confidence == Confidence::High) else {
                continue;
            };
            if given
                .iter()
                .any(|(seen, category)| *seen == payee && *category != sure.category_id)
            {
                return Err(BackendError::invalid(
                    "An always answer cannot give one payee two categories",
                ));
            }
            given.push((payee, sure.category_id.as_str()));
        }
        Ok(())
    }

    /// Accepts the suggestion of each listed item that has one; the rest are left alone.
    pub fn accept_suggestions(&mut self, ids: &[String]) -> Accepted {
        let mut accepted = 0;
        for id in ids {
            let suggested = self
                .inbox
                .iter()
                .find(|row| row.id == *id)
                .and_then(|row| match &row.kind {
                    InboxRowKind::Categorize(Some(suggestion)) => {
                        Some(suggestion.category_id.clone())
                    }
                    _ => None,
                });
            if let Some(category_id) = suggested {
                let resolution = Resolution::Categorize {
                    category_id,
                    always: false,
                };
                if self.resolve_inbox(id, resolution).is_ok() {
                    accepted += 1;
                }
            }
        }
        Accepted {
            accepted,
            counts: self.inbox_view().counts,
        }
    }
}

#[async_trait(?Send)]
impl InboxApi for FixtureBackend {
    async fn rescan_inbox(&self, ids: Vec<String>) -> Outcome<InboxRescanDone> {
        self.write(|state| {
            let mut done = InboxRescanDone {
                refreshed: 0,
                skipped: Vec::new(),
                counts: state.inbox_view().counts,
            };
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                if !seen.insert(id.clone()) {
                    continue;
                }
                let reason = match state.inbox.iter().find(|item| item.id == id) {
                    Some(item) if matches!(item.kind, InboxRowKind::Categorize(_)) => {
                        done.refreshed += 1;
                        continue;
                    }
                    Some(_) => InboxRescanSkipReason::WrongKind,
                    None => InboxRescanSkipReason::NotFound,
                };
                done.skipped.push(InboxRescanSkip { id, reason });
            }
            Ok(done)
        })
    }

    async fn inbox(&self) -> Outcome<Inbox> {
        self.read(|state| {
            Ok(Inbox {
                enabled: self.has_features,
                ..state.inbox_view()
            })
        })
    }

    async fn inbox_counts(&self) -> Outcome<InboxCounts> {
        self.read(|state| Ok(state.inbox_view().counts))
    }

    async fn resolve_inbox(&self, id: &str, resolution: Resolution) -> Outcome<InboxCounts> {
        self.write(|state| state.resolve_inbox(id, resolution))
    }

    async fn accept_suggestions(&self, ids: Vec<String>) -> Outcome<Accepted> {
        self.write(|state| Ok(state.accept_suggestions(&ids)))
    }

    async fn bulk_inbox(&self, input: InboxBulkInput) -> Outcome<InboxBulkDone> {
        self.write(|state| state.bulk_inbox(input))
    }
}
