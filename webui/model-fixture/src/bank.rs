//! Reconciling an account and mending its bank link.
use crate::seed::clock;
use crate::seed_bank::institution_domain;
use crate::state::{Outcome, State, TxRow};
use crate::sync::{DAILY_REQUESTS, SPENT_WAIT_SECS};
use fgbudget_webui_model::{
    BackendError, BankConnection, BankInstitution, ReconcileInput, Reconciliation, SyncState,
};

impl State {
    pub fn reconcile_account(
        &mut self,
        id: &str,
        input: ReconcileInput,
    ) -> Outcome<Reconciliation> {
        let today = clock().today;
        let row = self
            .accounts
            .iter()
            .find(|account| account.id == id)
            .ok_or(BackendError::NotFound)?;
        let adjustment = input.statement_balance - self.account(row).cleared_balance;
        if adjustment != 0 {
            let payee_id = self.payee_for("Reconciliation adjustment");
            let adjust = TxRow {
                id: self.new_id("tx"),
                date: today,
                account_id: id.to_owned(),
                payee_id,
                category_id: None,
                amount: adjustment,
                notes: String::new(),
                cleared: true,
                reconciled: false,
                pending: false,
                transfer_account_id: None,
                peer_id: None,
                splits: Vec::new(),
            };
            self.transactions.push(adjust);
        }
        let mut reconciled_count = 0;
        for transaction in self
            .transactions
            .iter_mut()
            .filter(|t| t.account_id == id && t.cleared && !t.reconciled)
        {
            transaction.reconciled = true;
            reconciled_count += 1;
        }
        if let Some(account) = self.accounts.iter_mut().find(|account| account.id == id) {
            account.last_reconciled = Some(today);
        }
        Ok(Reconciliation {
            reconciled_count,
            adjustment,
        })
    }

    pub fn reconnect_bank(&mut self, connection_id: &str, setup_token: &str) -> Outcome {
        if setup_token.trim().len() < 8 {
            return Err(BackendError::invalid("Paste the whole setup token"));
        }
        let connection = self
            .connections
            .iter_mut()
            .find(|c| c.id == connection_id)
            .ok_or(BackendError::NotFound)?;
        connection.state = SyncState::Ok;
        connection.message = None;
        connection.last_sync_at = Some(clock().now);
        Ok(())
    }

    /// The institutions of a connection's linked accounts, by name.
    fn institutions(&self, connection_id: &str) -> Vec<BankInstitution> {
        let mut found: Vec<BankInstitution> = Vec::new();
        let linked = self
            .bank_accounts
            .iter()
            .filter(|row| row.connection_id == connection_id && row.account_id.is_some());
        for name in linked.filter_map(|row| row.institution.as_deref()) {
            match found.iter_mut().find(|held| held.name == name) {
                Some(held) => held.account_count += 1,
                None => found.push(BankInstitution {
                    name: name.to_owned(),
                    domain: institution_domain(name),
                    account_count: 1,
                }),
            }
        }
        found.sort_by(|a, b| a.name.cmp(&b.name));
        found
    }

    /// The institution of the bank account that feeds a budget account.
    pub fn fed_institution(&self, account_id: &str) -> Option<String> {
        self.bank_accounts
            .iter()
            .find(|row| row.account_id.as_deref() == Some(account_id))
            .and_then(|row| row.institution.clone())
    }

    pub fn bank_connection_views(&self) -> Vec<BankConnection> {
        self.connections
            .iter()
            .map(|row| (row, self.institutions(&row.id)))
            .map(|(row, institutions)| BankConnection {
                id: row.id.clone(),
                // A connection is named by what it reaches; its own name stands until then.
                institution: match institutions.as_slice() {
                    [] => row.institution.clone(),
                    known => known
                        .iter()
                        .map(|held| held.name.as_str())
                        .collect::<Vec<_>>()
                        .join(", "),
                },
                institutions,
                state: row.state,
                last_sync_at: row.last_sync_at,
                message: row.message.clone(),
                requests_used: if self.is_bridge_spent {
                    DAILY_REQUESTS
                } else {
                    row.requests_used
                },
                requests_limit: DAILY_REQUESTS,
                request_frees_at: if self.is_bridge_spent {
                    Some(clock().now + i64::from(SPENT_WAIT_SECS))
                } else {
                    row.request_frees_at
                },
                account_ids: self
                    .accounts
                    .iter()
                    .filter(|account| account.connection_id.as_deref() == Some(&row.id))
                    .map(|account| account.id.clone())
                    .collect(),
            })
            .collect()
    }
}
