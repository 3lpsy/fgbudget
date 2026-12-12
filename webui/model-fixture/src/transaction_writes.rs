//! Transaction writes on the pretend server, each validated as a server would.
use crate::state::{Outcome, State, TxRow};
use fgbudget_webui_model::{BackendError, Transaction, TransactionInput};

impl State {
    fn ensure_valid(&self, input: &TransactionInput) -> Outcome {
        self.ensure_account(&input.account_id)?;
        if let Some(category) = &input.category_id {
            self.ensure_category(category)?;
        }
        if let Some(other) = &input.transfer_account_id {
            self.ensure_account(other)?;
            if *other == input.account_id {
                return Err(BackendError::invalid("A transfer needs two accounts"));
            }
            if !input.splits.is_empty() {
                return Err(BackendError::invalid("A transfer cannot be split"));
            }
        }
        if input.amount == 0 {
            return Err(BackendError::invalid("Enter an amount"));
        }
        if !input.splits.is_empty() {
            for split in &input.splits {
                if let Some(category) = &split.category_id {
                    self.ensure_category(category)?;
                }
            }
            let parts: Vec<i64> = input.splits.iter().map(|split| split.amount).collect();
            if !fgbudget_webui_money::is_balanced(input.amount, &parts) {
                return Err(BackendError::invalid(
                    "The split does not add up to the amount",
                ));
            }
        }
        Ok(())
    }

    /// Writes `input` over `row`, keeping what a form does not carry.
    fn apply(&mut self, row: &mut TxRow, input: &TransactionInput) {
        let before = crate::register::categories(row);
        let is_transfer = input.transfer_account_id.is_some();
        row.date = input.date;
        row.account_id = input.account_id.clone();
        row.payee_id = if is_transfer {
            None
        } else {
            self.payee_for(&input.payee_name)
        };
        let keeps_category = self.is_on_budget(&input.account_id)
            && input
                .transfer_account_id
                .as_ref()
                .is_none_or(|other| !self.is_on_budget(other));
        row.category_id = if !keeps_category || !input.splits.is_empty() {
            None
        } else {
            input.category_id.clone()
        };
        row.amount = input.amount;
        row.notes = input.notes.trim().to_owned();
        row.cleared = input.cleared;
        row.transfer_account_id = input.transfer_account_id.clone();
        row.splits = input.splits.clone();
        let categories = crate::register::categories(row);
        if categories.is_empty() {
            self.categorized_at.remove(&row.id);
        } else if before != categories {
            self.categorized_at
                .insert(row.id.clone(), crate::seed::CATEGORY_CHANGE.into());
        }
    }

    /// Keeps the other account's side of a transfer in step, or removes it.
    fn sync_peer(&mut self, row: &mut TxRow) {
        if let Some(peer_id) = row.peer_id.take() {
            self.transactions
                .retain(|transaction| transaction.id != peer_id);
        }
        if let Some(other) = row.transfer_account_id.clone() {
            let peer = TxRow {
                id: self.new_id("tx"),
                account_id: other,
                amount: -row.amount,
                category_id: None,
                transfer_account_id: Some(row.account_id.clone()),
                peer_id: Some(row.id.clone()),
                pending: false,
                reconciled: false,
                ..row.clone()
            };
            row.peer_id = Some(peer.id.clone());
            self.transactions.push(peer);
        }
    }

    pub fn create_transaction(&mut self, input: TransactionInput) -> Outcome<Transaction> {
        self.ensure_valid(&input)?;
        let mut row = TxRow {
            id: self.new_id("tx"),
            date: input.date,
            account_id: String::new(),
            payee_id: None,
            category_id: None,
            amount: 0,
            notes: String::new(),
            cleared: false,
            reconciled: false,
            pending: false,
            transfer_account_id: None,
            peer_id: None,
            splits: Vec::new(),
        };
        self.apply(&mut row, &input);
        self.sync_peer(&mut row);
        let view = self.transaction(&row);
        self.transactions.push(row);
        Ok(view)
    }

    pub fn update_transaction(
        &mut self,
        id: &str,
        input: TransactionInput,
    ) -> Outcome<Transaction> {
        self.ensure_valid(&input)?;
        let index = self
            .transactions
            .iter()
            .position(|row| row.id == id)
            .ok_or(BackendError::NotFound)?;
        let mut row = self.transactions.remove(index);
        if row.reconciled && row.amount != input.amount {
            self.transactions.insert(index, row);
            return Err(BackendError::Conflict(
                "A reconciled amount cannot change".into(),
            ));
        }
        self.apply(&mut row, &input);
        self.sync_peer(&mut row);
        let view = self.transaction(&row);
        self.transactions.push(row);
        Ok(view)
    }

    pub fn delete_transaction(&mut self, id: &str) -> Outcome {
        let row = self
            .transactions
            .iter()
            .find(|row| row.id == id)
            .ok_or(BackendError::NotFound)?;
        let peer = row.peer_id.clone();
        self.transactions
            .retain(|row| row.id != id && Some(&row.id) != peer.as_ref());
        // An inbox item about a transaction that is gone has nothing left to ask.
        self.inbox.retain(|item| item.transaction_id != id);
        Ok(())
    }

    /// Newest first; within a day, the order they were entered in, newest first.
    pub fn sorted_transactions(&self) -> Vec<Transaction> {
        let mut rows: Vec<(usize, &TxRow)> = self.transactions.iter().enumerate().collect();
        rows.sort_by(|a, b| b.1.date.cmp(&a.1.date).then(a.0.cmp(&b.0)));
        rows.into_iter()
            .map(|(_, row)| self.transaction(row))
            .collect()
    }
}
