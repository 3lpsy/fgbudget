//! What the pretend model proposes: the category most of a payee's transactions are filed
//! under. It reads only; nothing is written.
use crate::state::{Outcome, State, TxRow};
use fgbudget_webui_model::{
    BackendError, Confidence, Id, Suggested, SuggestionDraft, SuggestionItem, Suggestions,
};

/// The server's default `categorizer.suggest_max_items`.
const MOST: usize = 20;
/// From this many transactions under one category the pretend model is sure.
const SURE_FROM: usize = 3;
/// The payee the pretend model never finds a category for.
const UNKNOWN: &str = "Unknown Vendor";
const NO_FIT: &str = "The model found no category that fits";

impl State {
    /// The category most of the payee's transactions are filed under, and how many are.
    fn usual_category(&self, payee_id: &str) -> Option<(Id, usize)> {
        let mut counts: Vec<(Id, usize)> = Vec::new();
        let filed = self
            .transactions
            .iter()
            .filter(|row| row.payee_id.as_deref() == Some(payee_id))
            .filter_map(|row| row.category_id.clone());
        for category in filed {
            match counts.iter_mut().find(|(id, _)| *id == category) {
                Some((_, count)) => *count += 1,
                None => counts.push((category, 1)),
            }
        }
        // The first of equals wins, so the answer is the same every time.
        counts.into_iter().rev().max_by_key(|(_, count)| *count)
    }

    fn suggested(&self, payee_name: &str, is_typed: bool) -> Suggested {
        let payee = self
            .payees
            .iter()
            .find(|payee| payee.name.eq_ignore_ascii_case(payee_name.trim()));
        let usual = payee
            .filter(|payee| payee.name != UNKNOWN)
            .and_then(|payee| self.usual_category(&payee.id))
            .and_then(|(id, count)| Some((self.category_name(&id)?, id, count)));
        let known = payee.filter(|_| is_typed);
        let (payee_id, payee_name) = (
            known.map(|payee| payee.id.clone()),
            known.map(|payee| payee.name.clone()),
        );
        match (payee, usual) {
            (Some(payee), Some((name, id, count))) => Suggested {
                reason: format!("Most {} purchases are filed under {name}", payee.name),
                category_id: Some(id),
                category_name: Some(name),
                confidence: if count >= SURE_FROM {
                    Confidence::High
                } else {
                    Confidence::Low
                },
                payee_id,
                payee_name,
                notes: None,
            },
            _ => Suggested {
                category_id: None,
                category_name: None,
                confidence: Confidence::Low,
                reason: NO_FIT.to_owned(),
                payee_id,
                payee_name,
                notes: None,
            },
        }
    }

    /// The payee to go on, or nothing for a row that has no category of its own to suggest.
    fn suggestable(&self, row: &TxRow) -> Option<String> {
        let is_whole = row.transfer_account_id.is_none() && row.splits.is_empty();
        let payee = row.payee_id.as_deref().and_then(|id| self.payee_name(id));
        payee.filter(|_| is_whole)
    }

    pub fn suggest_for(&self, id: &str) -> Outcome<Suggested> {
        let row = self.row(id)?;
        let payee = self.suggestable(row).ok_or_else(|| {
            BackendError::invalid("This transaction has no category of its own to suggest")
        })?;
        Ok(self.suggested(&payee, false))
    }

    pub fn suggest_draft(&self, draft: &SuggestionDraft) -> Outcome<Suggested> {
        if self.account_name(&draft.account_id).is_none() {
            return Err(BackendError::NotFound);
        }
        if draft.payee_name.trim().is_empty() {
            return Err(BackendError::invalid("Enter a payee to suggest from"));
        }
        if draft.amount == 0 {
            return Err(BackendError::invalid("Enter an amount"));
        }
        Ok(self.suggested(&draft.payee_name, true))
    }

    pub fn suggest_many(&self, ids: &[Id]) -> Outcome<Suggestions> {
        let mut asked: Vec<&Id> = Vec::new();
        for id in ids {
            if !asked.contains(&id) {
                asked.push(id);
            }
        }
        if asked.is_empty() || asked.len() > MOST {
            return Err(BackendError::invalid(format!(
                "Name 1 to {MOST} transactions at a time"
            )));
        }
        let items = asked.into_iter().map(|id| {
            let found = self.row(id).ok().map(|row| self.suggestable(row));
            let (suggestion, error) = match found {
                None => (None, Some("not_found")),
                Some(None) => (None, Some("not_applicable")),
                Some(Some(payee)) => (Some(self.suggested(&payee, false)), None),
            };
            SuggestionItem {
                id: id.clone(),
                suggestion,
                error: error.map(str::to_owned),
            }
        });
        Ok(Suggestions {
            items: items.collect(),
        })
    }
}
