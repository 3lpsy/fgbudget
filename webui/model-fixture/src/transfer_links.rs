//! Linking two plain rows of two accounts as the halves of one transfer, and undoing it.
use crate::merge_candidates::{TOLERANCE_PERCENT, WINDOW_DAYS, days_apart, larger, size_off};
use crate::state::{InboxRowKind, Outcome, State, TxRow};
use fgbudget_webui_model::{BackendError, SplitApart, Transaction};

/// One link that stands: both rows as they were before it, so a split-apart gives that back.
pub(super) struct LinkRow {
    asked: TxRow,
    is_created_peer: bool,
    other: TxRow,
}

impl LinkRow {
    fn is_side(&self, id: &str) -> bool {
        self.asked.id == id || self.other.id == id
    }
}

impl State {
    pub(super) fn is_linked(&self, id: &str) -> bool {
        self.merges.linked.iter().any(|link| link.is_side(id))
    }

    pub(super) fn is_on_budget(&self, account_id: &str) -> bool {
        self.accounts
            .iter()
            .any(|account| account.id == account_id && account.on_budget)
    }

    fn ensure_transfer_pair(&self, asked: &TxRow, other: &TxRow) -> Outcome {
        let is_plain = |row: &TxRow| {
            row.peer_id.is_none() && row.transfer_account_id.is_none() && row.splits.is_empty()
        };
        let refusal = if asked.id == other.id {
            Some("A transaction cannot be linked with itself")
        } else if asked.account_id == other.account_id {
            Some("The two halves of a transfer are in two accounts")
        } else if !is_plain(asked) || !is_plain(other) {
            Some("A transfer or a split is not linked")
        } else if asked.amount.signum() * other.amount.signum() != -1 {
            Some("One must be money in and the other money out")
        } else if size_off(asked, other) * 100 > larger(asked, other) * TOLERANCE_PERCENT {
            Some("The two amounts are too far apart")
        } else if days_apart(asked, other) > WINDOW_DAYS {
            Some("The two dates are too far apart")
        } else {
            None
        };
        if let Some(why) = refusal {
            return Err(BackendError::invalid(why));
        }
        self.ensure_unlocked(asked)?;
        self.ensure_unlocked(other)
    }

    /// Makes `id` and `other_id` each other's side of one transfer. Both stay, each with its
    /// own amount and day; the payee goes, and the category unless one account is off budget.
    pub fn link_transfer(&mut self, id: &str, other_id: &str) -> Outcome<Transaction> {
        self.link_pair(id, other_id, false)
    }

    pub(super) fn link_pair(
        &mut self,
        id: &str,
        other_id: &str,
        is_created_peer: bool,
    ) -> Outcome<Transaction> {
        let (asked, other) = (self.row(id)?.clone(), self.row(other_id)?.clone());
        self.ensure_transfer_pair(&asked, &other)?;
        let keeps_category =
            self.is_on_budget(&asked.account_id) != self.is_on_budget(&other.account_id);
        for (own, peer) in [(&asked, &other), (&other, &asked)] {
            if let Some(row) = self.transactions.iter_mut().find(|row| row.id == own.id) {
                row.payee_id = None;
                row.transfer_account_id = Some(peer.account_id.clone());
                row.peer_id = Some(peer.id.clone());
                if !keeps_category {
                    row.category_id = None;
                }
            }
        }
        // A transfer needs no category: the inbox stops asking for one.
        self.inbox.retain(|item| {
            let is_asking = matches!(item.kind, InboxRowKind::Categorize(_));
            !(is_asking && (item.transaction_id == id || item.transaction_id == other_id))
        });
        self.merges.forget_apart(id, other_id);
        self.merges.linked.push(LinkRow {
            asked,
            other,
            is_created_peer,
        });
        self.transaction_by_id(id).ok_or(BackendError::NotFound)
    }

    /// Undoes the link standing on `id`, asked on either half: both are plain rows again with
    /// the payee and category they had, and the pair is remembered as not one transfer.
    pub(super) fn unlink_transfer(&mut self, id: &str) -> Outcome<SplitApart> {
        let links = &self.merges.linked;
        let index = links
            .iter()
            .rposition(|link| link.is_side(id))
            .ok_or(BackendError::NotFound)?;
        for before in [&links[index].asked, &links[index].other] {
            if let Ok(row) = self.row(&before.id) {
                self.ensure_unlocked(row)?;
            }
        }
        let link = self.merges.linked.remove(index);
        let (asked_id, other_id) = (link.asked.id.clone(), link.other.id.clone());
        // An edit of one half writes its other side anew; that copy goes with the link.
        self.transactions.retain(|row| {
            let is_half = row.id == asked_id || row.id == other_id;
            let is_copy = row
                .peer_id
                .as_ref()
                .is_some_and(|peer| *peer == asked_id || *peer == other_id);
            is_half || !is_copy
        });
        for before in [&link.asked, &link.other] {
            if let Some(row) = self.transactions.iter_mut().find(|row| row.id == before.id) {
                row.transfer_account_id = None;
                row.peer_id = None;
                row.payee_id = before.payee_id.clone();
                row.category_id = before.category_id.clone();
            }
        }
        if link.is_created_peer {
            self.transactions.retain(|row| row.id != other_id);
            return Ok(SplitApart {
                kept: None,
                restored: self
                    .transaction_by_id(&asked_id)
                    .ok_or(BackendError::NotFound)?,
            });
        }
        // The half the link was asked on stays deleted when it was; the other comes back.
        if self.row(&other_id).is_err() {
            self.transactions.push(link.other);
        }
        self.merges.keep_apart(&asked_id, &other_id);
        Ok(SplitApart {
            kept: self.transaction_by_id(&asked_id),
            restored: self
                .transaction_by_id(&other_id)
                .ok_or(BackendError::NotFound)?,
        })
    }
}
