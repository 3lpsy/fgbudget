//! One change to many transactions, and one answer to many inbox items.
use crate::state::{InboxRowKind, Outcome, State, TxRow};
use fgbudget_webui_model::{
    BackendError, BulkAction, BulkDone, BulkInput, CommonPayee, InboxBulkAction, InboxBulkDone,
    InboxBulkInput, InboxRules, PayeeInput, Previous, Resolution, Skipped,
};

/// The most rows one call takes: the server's default `bulk.max_items`.
const MOST: usize = 500;

fn skip(id: &str, reason: &str) -> Skipped {
    Skipped {
        id: id.to_owned(),
        reason: reason.to_owned(),
    }
}

fn held(row: &TxRow) -> Previous {
    Previous {
        id: row.id.clone(),
        category_id: row.category_id.clone(),
        payee_id: row.payee_id.clone(),
        cleared: row.cleared,
    }
}

impl State {
    /// Why `action` leaves this row alone, if it does.
    fn bulk_refusal(&self, row: &TxRow, action: &BulkAction) -> Option<&'static str> {
        let is_transfer = row.peer_id.is_some() || row.transfer_account_id.is_some();
        let touches_category = matches!(action, BulkAction::SetCategory { .. });
        if row.reconciled {
            Some("reconciled")
        } else if self.is_closed(&row.account_id) {
            Some("closed_account")
        } else if is_transfer
            && matches!(
                action,
                BulkAction::SetCategory { .. } | BulkAction::SetPayee { .. }
            )
        {
            Some("transfer")
        } else if touches_category && !row.splits.is_empty() {
            Some("split")
        } else {
            None
        }
    }

    pub fn bulk_transactions(&mut self, input: BulkInput) -> Outcome<BulkDone> {
        let mut ids = input.ids;
        if let Some(filter) = &input.filter {
            ids = self
                .sorted_transactions()
                .iter()
                .filter(|row| self.is_listed(filter, row))
                .map(|row| row.id.clone())
                .collect();
            if ids.len() > MOST {
                return Err(BackendError::Conflict(format!(
                    "{} transactions match, more than the {MOST} one action takes",
                    ids.len()
                )));
            }
        }
        if let BulkAction::Restore { rows } = &input.action {
            ids = rows.iter().map(|row| row.id.clone()).collect();
        }
        ids.dedup();
        if (ids.is_empty() && input.filter.is_none()) || ids.len() > MOST {
            return Err(BackendError::invalid(format!(
                "Choose between 1 and {MOST} transactions"
            )));
        }
        let payee_id = match &input.action {
            BulkAction::SetCategory {
                category_id: Some(category),
            } => {
                self.ensure_category(category)?;
                None
            }
            BulkAction::SetPayee { payee_name } => Some(self.payee_named(payee_name)?),
            _ => None,
        };
        let (mut applied, mut skipped, mut previous) = (0_u32, Vec::new(), Vec::new());
        for id in &ids {
            let Some(index) = self.transactions.iter().position(|row| row.id == *id) else {
                skipped.push(skip(id, "not_found"));
                continue;
            };
            if let Some(reason) = self.bulk_refusal(&self.transactions[index], &input.action) {
                skipped.push(skip(id, reason));
                continue;
            }
            applied += 1;
            if input.action == BulkAction::Delete {
                self.delete_transaction(id)?;
                continue;
            }
            let row = &mut self.transactions[index];
            match &input.action {
                BulkAction::SetCategory { category_id } => {
                    previous.push(held(row));
                    row.category_id = category_id.clone();
                }
                BulkAction::SetPayee { .. } => {
                    previous.push(held(row));
                    row.payee_id = payee_id.clone();
                }
                BulkAction::SetCleared { cleared } => {
                    previous.push(held(row));
                    row.cleared = *cleared;
                }
                BulkAction::Restore { rows } => {
                    if let Some(before) = rows.iter().find(|before| before.id == *id) {
                        row.category_id = before.category_id.clone();
                        row.payee_id = before.payee_id.clone();
                        row.cleared = before.cleared;
                    }
                }
                BulkAction::Delete => {}
            }
        }
        if let BulkAction::SetCategory {
            category_id: Some(_),
        } = &input.action
        {
            // Filed by hand: the inbox has nothing left to ask about these.
            let filed: Vec<&str> = previous.iter().map(|row| row.id.as_str()).collect();
            self.inbox.retain(|item| {
                !(matches!(item.kind, InboxRowKind::Categorize(_))
                    && filed.contains(&item.transaction_id.as_str()))
            });
        }
        let common_payee = self.common_payee(&input.action, &previous);
        Ok(BulkDone {
            applied,
            skipped,
            previous,
            common_payee,
        })
    }

    fn payee_named(&mut self, name: &str) -> Outcome<String> {
        let name = name.trim();
        if name.is_empty() {
            return Err(BackendError::invalid("A payee needs a name"));
        }
        if let Some(payee) = self.payees.iter().find(|payee| payee.name == name) {
            return Ok(payee.id.clone());
        }
        let made = self.create_payee(PayeeInput {
            name: name.to_owned(),
        })?;
        Ok(made.id)
    }

    fn common_payee(&self, action: &BulkAction, changed: &[Previous]) -> Option<CommonPayee> {
        if !matches!(action, BulkAction::SetCategory { .. }) {
            return None;
        }
        let first = changed.first()?.payee_id.clone()?;
        let is_shared = changed
            .iter()
            .all(|row| row.payee_id.as_ref() == Some(&first));
        let payee = self.payees.iter().find(|payee| payee.id == first)?;
        is_shared.then(|| CommonPayee {
            id: payee.id.clone(),
            name: payee.name.clone(),
        })
    }

    pub fn bulk_inbox(&mut self, input: InboxBulkInput) -> Outcome<InboxBulkDone> {
        if input.ids.is_empty() || input.ids.len() > MOST {
            return Err(BackendError::invalid(format!(
                "Choose between 1 and {MOST} items"
            )));
        }
        if let InboxBulkAction::Categorize { category_id, .. } = &input.action {
            self.ensure_category(category_id)?;
        }
        self.ensure_one_category(&input)?;
        let (mut applied, mut skipped, mut rules) = (0_u32, Vec::new(), InboxRules::default());
        for id in &input.ids {
            let Some(item) = self.inbox.iter().find(|item| item.id == *id) else {
                skipped.push(skip(id, "not_found"));
                continue;
            };
            let answer = match (&input.action, &item.kind) {
                (
                    InboxBulkAction::Accept { always },
                    InboxRowKind::Categorize(Some(suggestion)),
                ) if suggestion.confidence == fgbudget_webui_model::Confidence::High => {
                    Ok(Some(Resolution::Categorize {
                        category_id: suggestion.category_id.clone(),
                        always: *always,
                    }))
                }
                (InboxBulkAction::Accept { .. }, InboxRowKind::Categorize(_)) => {
                    Err("no_suggestion")
                }
                (
                    InboxBulkAction::Categorize {
                        category_id,
                        always,
                    },
                    InboxRowKind::Categorize(_),
                ) => Ok(Some(Resolution::Categorize {
                    category_id: category_id.clone(),
                    always: *always,
                })),
                (InboxBulkAction::KeepBoth, InboxRowKind::Duplicate { .. }) => {
                    Ok(Some(Resolution::KeepBoth))
                }
                (InboxBulkAction::Dismiss, InboxRowKind::Duplicate { .. }) => {
                    Ok(Some(Resolution::KeepBoth))
                }
                (InboxBulkAction::Dismiss, InboxRowKind::Receipt(_)) => {
                    Ok(Some(Resolution::RejectReceipt))
                }
                // Left without a category and not asked about again.
                (InboxBulkAction::Dismiss, InboxRowKind::Categorize(_)) => Ok(None),
                _ => Err("wrong_kind"),
            };
            match answer {
                Err(reason) => skipped.push(skip(id, reason)),
                Ok(Some(resolution)) => {
                    let made = self.answer_item(id, resolution)?;
                    rules.made.extend(made.made);
                    rules.moved.extend(made.moved);
                    applied += 1;
                }
                Ok(None) => {
                    self.inbox.retain(|item| item.id != *id);
                    applied += 1;
                }
            }
        }
        Ok(InboxBulkDone {
            applied,
            skipped,
            rules,
            counts: self.inbox_view().counts,
        })
    }
}
