//! Rows to the view types: ids resolved to names, counts and balances added up.
use crate::state::{AccountRow, InboxRow, InboxRowKind, State, TxRow};
use fgbudget_webui_model::{
    Account, AccountSync, Inbox, InboxCounts, InboxItem, InboxKind, MergeKind, Split, SyncState,
    Transaction,
};

impl State {
    pub fn transaction(&self, row: &TxRow) -> Transaction {
        let on_budget = self
            .accounts
            .iter()
            .any(|account| account.id == row.account_id && account.on_budget);
        let is_transfer = row.transfer_account_id.is_some();
        let payee_name = match (&row.transfer_account_id, &row.payee_id) {
            (Some(other), _) => {
                let name = self.account_name(other).unwrap_or_default();
                if row.amount <= 0 {
                    format!("Transfer to {name}")
                } else {
                    format!("Transfer from {name}")
                }
            }
            (None, Some(payee)) => self.payee_name(payee).unwrap_or_default(),
            (None, None) => String::new(),
        };
        Transaction {
            id: row.id.clone(),
            date: row.date,
            categorized_at: self.categorized_at.get(&row.id).cloned(),
            account_id: row.account_id.clone(),
            account_name: self.account_name(&row.account_id).unwrap_or_default(),
            payee_id: row.payee_id.clone(),
            has_transfer_text: !is_transfer
                && crate::merge_candidates::is_transfer_text(&payee_name),
            payee_name,
            category_id: row.category_id.clone(),
            category_name: row
                .category_id
                .as_deref()
                .and_then(|id| self.category_name(id)),
            amount: row.amount,
            notes: row.notes.clone(),
            cleared: row.cleared,
            reconciled: row.reconciled,
            imported: self.imported.contains(&row.id),
            pending: row.pending,
            transfer_account_id: row.transfer_account_id.clone(),
            transfer_transaction_id: row.peer_id.clone(),
            transfer_account_name: row
                .transfer_account_id
                .as_deref()
                .and_then(|id| self.account_name(id)),
            splits: row
                .splits
                .iter()
                .map(|split| Split {
                    category_id: split.category_id.clone(),
                    category_name: split
                        .category_id
                        .as_deref()
                        .and_then(|id| self.category_name(id)),
                    amount: split.amount,
                    notes: split.notes.clone(),
                })
                .collect(),
            needs_category: on_budget
                && !is_transfer
                && row.category_id.is_none()
                && row.splits.is_empty(),
            merged: self.merged(row),
            recurring_id: self.recurring_link(&row.id),
            mail_id: self.mail_link(&row.id),
        }
    }

    pub fn transaction_by_id(&self, id: &str) -> Option<Transaction> {
        self.transactions
            .iter()
            .find(|row| row.id == id)
            .map(|row| self.transaction(row))
    }

    pub fn account(&self, row: &AccountRow) -> Account {
        let own = || {
            self.transactions
                .iter()
                .filter(|transaction| transaction.account_id == row.id)
        };
        let connection = row
            .connection_id
            .as_deref()
            .and_then(|id| self.connections.iter().find(|c| c.id == id));
        let count = |is_counted: fn(&TxRow) -> bool| {
            u32::try_from(own().filter(|t| is_counted(t)).count()).unwrap_or(u32::MAX)
        };
        Account {
            id: row.id.clone(),
            name: row.name.clone(),
            kind: row.kind,
            on_budget: row.on_budget,
            closed: row.closed,
            balance: own().map(|transaction| transaction.amount).sum(),
            cleared_balance: own()
                .filter(|transaction| transaction.cleared)
                .map(|transaction| transaction.amount)
                .sum(),
            uncleared_count: count(|transaction| !transaction.cleared && !transaction.pending),
            pending_count: count(|transaction| transaction.pending),
            last_reconciled: row.last_reconciled,
            updated: own().map(|transaction| transaction.date).max(),
            sync: match connection {
                Some(connection) => AccountSync {
                    state: connection.state,
                    connection_id: Some(connection.id.clone()),
                    last_sync_at: connection.last_sync_at,
                    message: connection.message.clone(),
                    bank_balance: None,
                    bank_balance_at: None,
                    difference: None,
                    institution: self.fed_institution(&row.id),
                },
                None => AccountSync {
                    state: SyncState::Manual,
                    connection_id: None,
                    last_sync_at: None,
                    message: None,
                    bank_balance: None,
                    bank_balance_at: None,
                    difference: None,
                    institution: None,
                },
            },
        }
    }

    fn inbox_item(&self, row: &InboxRow) -> Option<InboxItem> {
        let kind = match &row.kind {
            InboxRowKind::Categorize(suggestion) => InboxKind::Categorize {
                suggestion: suggestion.clone(),
            },
            InboxRowKind::Receipt(receipt) => InboxKind::Receipt {
                receipt: receipt.clone(),
            },
            InboxRowKind::Duplicate {
                other_id,
                entered_by,
            } => InboxKind::Duplicate {
                other: Box::new(self.transaction_by_id(other_id)?),
                entered_by: entered_by.clone(),
                link: MergeKind::Merge,
            },
        };
        Some(InboxItem {
            id: row.id.clone(),
            transaction: self.transaction_by_id(&row.transaction_id)?,
            kind,
        })
    }

    pub fn inbox_view(&self) -> Inbox {
        let items: Vec<InboxItem> = self
            .inbox
            .iter()
            .filter_map(|row| self.inbox_item(row))
            .collect();
        let count = |is_kind: fn(&InboxKind) -> bool| {
            u32::try_from(items.iter().filter(|item| is_kind(&item.kind)).count())
                .unwrap_or(u32::MAX)
        };
        Inbox {
            enabled: true,
            counts: InboxCounts {
                total: u32::try_from(items.len()).unwrap_or(u32::MAX),
                categorize: count(|kind| matches!(kind, InboxKind::Categorize { .. })),
                receipts: count(|kind| matches!(kind, InboxKind::Receipt { .. })),
                duplicates: count(|kind| matches!(kind, InboxKind::Duplicate { .. })),
            },
            items,
        }
    }
}
