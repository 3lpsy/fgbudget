//! Merging two transactions that are one, and splitting them apart again.
use crate::merge_across::is_counterpart;
use crate::state::{InboxRowKind, Outcome, State, TxRow};
use crate::transfer_links::LinkRow;
use fgbudget_webui_model::{BackendError, Id, MergeKind, Merged, SplitApart, Transaction};

/// One merge that stands: what both rows held, so a split-apart can give it back.
pub(super) struct MergeRow {
    pub(super) before: TxRow,
    pub(super) written: TxRow,
    pub(super) absorbed: TxRow,
    pub(super) was_kept_imported: bool,
    pub(super) was_absorbed_imported: bool,
}

#[derive(Default)]
pub(super) struct MergeBook {
    /// Newest last.
    pub(super) standing: Vec<MergeRow>,
    /// The pairs linked as one transfer, newest last.
    pub(super) linked: Vec<LinkRow>,
    /// Pairs a person said are not one purchase.
    apart: Vec<(Id, Id)>,
}

impl MergeBook {
    pub fn is_apart(&self, one: &str, other: &str) -> bool {
        self.apart
            .iter()
            .any(|(a, b)| (a == one && b == other) || (a == other && b == one))
    }

    pub fn keep_apart(&mut self, one: &str, other: &str) {
        if !self.is_apart(one, other) {
            self.apart.push((one.to_owned(), other.to_owned()));
        }
    }

    pub(super) fn forget_apart(&mut self, one: &str, other: &str) {
        self.apart
            .retain(|(a, b)| !((a == one && b == other) || (a == other && b == one)));
    }
}

/// A field edited since the merge keeps the edit; the rest returns to what it held before.
fn give_back(kept: &mut TxRow, merge: &MergeRow) {
    let (before, written) = (&merge.before, &merge.written);
    if kept.amount == written.amount {
        kept.amount = before.amount;
    }
    if kept.date == written.date {
        kept.date = before.date;
    }
    if kept.cleared == written.cleared {
        kept.cleared = before.cleared;
    }
    if kept.payee_id == written.payee_id {
        kept.payee_id = before.payee_id.clone();
    }
    if kept.category_id == written.category_id {
        kept.category_id = before.category_id.clone();
    }
    if kept.notes == written.notes {
        kept.notes = before.notes.clone();
    }
    if kept.splits == written.splits {
        kept.splits = before.splits.clone();
    }
}

impl State {
    pub(super) fn row(&self, id: &str) -> Outcome<&TxRow> {
        self.transactions
            .iter()
            .find(|row| row.id == id)
            .ok_or(BackendError::NotFound)
    }

    pub(super) fn is_closed(&self, account_id: &str) -> bool {
        self.accounts
            .iter()
            .any(|account| account.id == account_id && account.closed)
    }

    /// The merges standing on `row`, for its view. None when nothing was merged into it.
    pub fn merged(&self, row: &TxRow) -> Option<Merged> {
        let standing = self.merges.standing.iter();
        let is_linked = self.is_linked(&row.id);
        let count =
            standing.filter(|merge| merge.before.id == row.id).count() + usize::from(is_linked);
        (count > 0).then(|| Merged {
            count: u32::try_from(count).unwrap_or(u32::MAX),
            can_split: !row.reconciled && !self.is_closed(&row.account_id),
            // A linked row is a transfer and takes no merge here, so its link is the newest.
            kind: if is_linked {
                MergeKind::Transfer
            } else {
                MergeKind::Merge
            },
        })
    }

    pub(super) fn ensure_unlocked(&self, row: &TxRow) -> Outcome {
        if row.reconciled {
            return Err(BackendError::Conflict(
                "A reconciled transaction is neither merged nor split apart".into(),
            ));
        }
        if self.is_closed(&row.account_id) {
            return Err(BackendError::Conflict("Reopen the account first".into()));
        }
        Ok(())
    }

    fn ensure_mergeable(&self, kept: &TxRow, other: &TxRow) -> Outcome {
        let refusal = if kept.id == other.id {
            Some("A transaction cannot be merged with itself")
        } else if is_counterpart(kept, other) {
            None
        } else if kept.account_id != other.account_id {
            Some("Both must be in the same account")
        } else if (kept.amount < 0) != (other.amount < 0) {
            Some("Money in and money out cannot be merged")
        } else if kept.peer_id.is_some() || other.peer_id.is_some() {
            // Only a transfer's other side takes a merge here.
            Some("A transfer is not merged here")
        } else {
            None
        };
        if let Some(why) = refusal {
            return Err(BackendError::invalid(why));
        }
        self.ensure_unlocked(kept)?;
        self.ensure_unlocked(other)
    }

    /// Merges `other_id` into `id`. The bank's row gives the amount and the day, the person's
    /// the payee, category and notes; the inbox's `merge` answer is this same merge.
    pub fn merge_pair(&mut self, id: &str, other_id: &str) -> Outcome<Transaction> {
        let (before, absorbed) = (self.row(id)?.clone(), self.row(other_id)?.clone());
        self.ensure_mergeable(&before, &absorbed)?;
        if is_counterpart(&before, &absorbed) {
            return self.merge_counterpart(before, absorbed);
        }
        let was_kept_imported = self.imported.contains(id);
        let was_absorbed_imported = self.imported.contains(other_id);
        let bank = if was_absorbed_imported && !was_kept_imported {
            &absorbed
        } else {
            &before
        };
        let (person, rest) = if was_kept_imported && !was_absorbed_imported {
            (&absorbed, &before)
        } else {
            (&before, &absorbed)
        };
        let mut written = before.clone();
        written.amount = bank.amount;
        written.date = bank.date;
        written.cleared = before.cleared || absorbed.cleared;
        written.payee_id = person.payee_id.clone().or_else(|| rest.payee_id.clone());
        written.category_id = person
            .category_id
            .clone()
            .or_else(|| rest.category_id.clone());
        if person.notes.is_empty() {
            written.notes = rest.notes.clone();
        } else {
            written.notes = person.notes.clone();
        }
        if written.splits.is_empty() {
            written.splits = absorbed.splits.clone();
        }
        if !written.splits.is_empty() {
            let parts: Vec<i64> = written.splits.iter().map(|split| split.amount).collect();
            if !fgbudget_webui_money::is_balanced(written.amount, &parts) {
                return Err(BackendError::Conflict("Change the split first".into()));
            }
            written.category_id = None;
        }
        self.transactions.retain(|row| row.id != other_id);
        if let Some(kept) = self.transactions.iter_mut().find(|row| row.id == id) {
            *kept = written.clone();
        }
        if was_absorbed_imported {
            self.imported.remove(other_id);
            self.imported.insert(id.to_owned());
        }
        self.merges.forget_apart(id, other_id);
        self.merges.standing.push(MergeRow {
            before,
            written,
            absorbed,
            was_kept_imported,
            was_absorbed_imported,
        });
        self.transaction_by_id(id).ok_or(BackendError::NotFound)
    }

    /// `merge_pair` from the transaction's own sheet: the inbox stops asking about the pair.
    pub fn merge_transactions(&mut self, id: &str, other_id: &str) -> Outcome<Transaction> {
        let merged = self.merge_pair(id, other_id)?;
        self.inbox.retain(|item| match &item.kind {
            InboxRowKind::Duplicate {
                other_id: asked, ..
            } => {
                let pair = (item.transaction_id.as_str(), asked.as_str());
                pair != (id, other_id) && pair != (other_id, id)
            }
            _ => true,
        });
        Ok(merged)
    }

    /// Undoes the newest merge or link standing on `id` and remembers the pair as not the same.
    pub fn split_apart(&mut self, id: &str) -> Outcome<SplitApart> {
        if self.is_linked(id) {
            return self.unlink_transfer(id);
        }
        let standing = &self.merges.standing;
        let index = standing
            .iter()
            .rposition(|merge| merge.before.id == id)
            .ok_or(BackendError::NotFound)?;
        if let Ok(kept) = self.row(id) {
            self.ensure_unlocked(kept)?;
        }
        let merge = self.merges.standing.remove(index);
        if let Some(kept) = self.transactions.iter_mut().find(|row| row.id == id) {
            give_back(kept, &merge);
        }
        let restored_id = merge.absorbed.id.clone();
        if merge.was_absorbed_imported {
            self.imported.insert(restored_id.clone());
            if !merge.was_kept_imported {
                self.imported.remove(id);
            }
        }
        self.merges.keep_apart(id, &restored_id);
        self.transactions.push(merge.absorbed);
        Ok(SplitApart {
            kept: self.transaction_by_id(id),
            restored: self
                .transaction_by_id(&restored_id)
                .ok_or(BackendError::NotFound)?,
        })
    }
}
