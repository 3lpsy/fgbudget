//! The selected register row wins over creating a second record of the same payment.
use crate::state::{Outcome, State, TxRow};
use fgbudget_webui_model::{BackendError, ConfirmTransfer, Transaction};

impl State {
    pub fn confirm_transfer(&mut self, id: &str, input: ConfirmTransfer) -> Outcome<Transaction> {
        let asked = self.row(id)?.clone();
        self.ensure_unlocked(&asked)?;
        self.ensure_account(&input.account_id)?;
        if asked.account_id == input.account_id || self.is_closed(&input.account_id) {
            return Err(BackendError::invalid("Choose another open account"));
        }
        if let Some(peer_id) = asked.peer_id.as_deref() {
            if asked.transfer_account_id.as_ref() == Some(&input.account_id)
                && input
                    .other_id
                    .as_deref()
                    .is_none_or(|other| other == peer_id)
            {
                return Ok(self.transaction(&asked));
            }
            return Err(BackendError::Conflict(
                "The transaction already has another transfer".into(),
            ));
        }
        if asked.amount == 0 || !asked.splits.is_empty() {
            return Err(BackendError::invalid("Choose a plain transaction"));
        }
        let on_budget = self.is_on_budget(&asked.account_id);
        let crossing = on_budget != self.is_on_budget(&input.account_id);
        let mut category = input.category_id;
        if crossing {
            if category.is_none() {
                category = if on_budget {
                    asked.category_id.clone()
                } else {
                    input
                        .other_id
                        .as_deref()
                        .and_then(|id| self.row(id).ok()?.category_id.clone())
                };
            }
            let selected = category.as_deref().ok_or_else(|| {
                BackendError::invalid("Choose a category for the on-budget account")
            })?;
            if !self.categories.iter().any(|row| {
                row.id == selected
                    && !row.hidden
                    && self
                        .groups
                        .iter()
                        .any(|group| group.id == row.group_id && !group.hidden)
            }) {
                return Err(BackendError::invalid("Choose a visible category"));
            }
        } else if category.is_some() {
            return Err(BackendError::invalid(
                "This transfer does not take a category",
            ));
        }
        let created = input.other_id.is_none();
        let peer = match input.other_id {
            Some(other) => {
                let row = self.row(&other)?;
                if row.account_id != input.account_id || !self.is_confirmation_peer(&asked, row) {
                    return Err(BackendError::invalid("Choose a matching transaction"));
                }
                other
            }
            None => {
                if self.transactions.iter().any(|row| {
                    row.account_id == input.account_id && self.is_confirmation_peer(&asked, row)
                }) {
                    return Err(BackendError::Conflict(
                        "Choose the matching register row".to_owned(),
                    ));
                }
                let amount = asked
                    .amount
                    .checked_neg()
                    .ok_or_else(|| BackendError::invalid("Amount is out of range"))?;
                let other = self.new_id("tx");
                self.transactions.push(TxRow {
                    id: other.clone(),
                    account_id: input.account_id,
                    amount,
                    cleared: false,
                    payee_id: None,
                    category_id: None,
                    pending: false,
                    ..asked.clone()
                });
                other
            }
        };
        if let Err(error) = self.link_pair(id, &peer, created) {
            if created {
                self.transactions.retain(|row| row.id != peer);
            }
            return Err(error);
        }
        if crossing {
            for row in &mut self.transactions {
                if row.id == asked.id || row.id == peer {
                    row.category_id = if (row.id == asked.id) == on_budget {
                        category.clone()
                    } else {
                        None
                    };
                }
            }
        }
        self.transaction_by_id(id).ok_or(BackendError::NotFound)
    }
}
