//! Accounts: made, renamed, closed and reopened.
use async_trait::async_trait;

use crate::backend::FixtureBackend;
use crate::seed::clock;
use crate::state::{AccountRow, Outcome, State, TxRow, clean_name};
use fgbudget_webui_model::{
    Account, AccountApi, AccountInput, AccountPatch, BackendError, BankConnection, BankConnections,
    BankLinkInput, BankRangeExport, BankRangeExportInput, BankRangeInput, BankRangeSync,
    BankTokenInput, CloseAccountInput, ProviderAccounts, ReconcileInput, Reconciliation,
    SyncRequest, TransactionInput,
};

impl State {
    fn ensure_free_name(&self, name: &str, own_id: Option<&str>) -> Outcome {
        let is_taken = self.accounts.iter().any(|account| {
            Some(account.id.as_str()) != own_id && account.name.eq_ignore_ascii_case(name)
        });
        if is_taken {
            return Err(BackendError::Conflict(
                "An account has that name already".into(),
            ));
        }
        Ok(())
    }

    pub fn create_account(&mut self, input: AccountInput) -> Outcome<Account> {
        let name = clean_name(&input.name)?;
        self.ensure_free_name(&name, None)?;
        let id = self.new_id("acct");
        let today = clock().today;
        self.accounts.push(AccountRow {
            id: id.clone(),
            name,
            kind: input.kind,
            on_budget: input.on_budget,
            connection_id: None,
            last_reconciled: None,
            closed: false,
        });
        if input.starting_balance != 0 {
            let payee_id = self.payee_for("Starting balance");
            let category_id = input.on_budget.then(|| "cat-other-income".to_owned());
            let row = TxRow {
                id: self.new_id("tx"),
                date: today,
                account_id: id.clone(),
                payee_id,
                category_id,
                amount: input.starting_balance,
                notes: String::new(),
                cleared: true,
                reconciled: false,
                pending: false,
                transfer_account_id: None,
                peer_id: None,
                splits: Vec::new(),
            };
            self.transactions.push(row);
        }
        let row = self
            .accounts
            .iter()
            .find(|account| account.id == id)
            .ok_or(BackendError::NotFound)?;
        Ok(self.account(row))
    }

    pub fn update_account(&mut self, id: &str, patch: AccountPatch) -> Outcome {
        let name = patch.name.as_deref().map(clean_name).transpose()?;
        if let Some(name) = &name {
            self.ensure_free_name(name, Some(id))?;
        }
        let row = self
            .accounts
            .iter_mut()
            .find(|account| account.id == id)
            .ok_or(BackendError::NotFound)?;
        if let Some(name) = name {
            row.name = name;
        }
        if let Some(kind) = patch.kind {
            row.kind = kind;
        }
        if let Some(on_budget) = patch.on_budget {
            row.on_budget = on_budget;
        }
        Ok(())
    }

    /// What the account still holds leaves as a transfer; an account with money in it and
    /// nowhere to send it stays open.
    pub fn close_account(&mut self, id: &str, input: CloseAccountInput) -> Outcome {
        let row = self
            .accounts
            .iter()
            .find(|account| account.id == id)
            .ok_or(BackendError::NotFound)?;
        let balance = self.account(row).balance;
        match (balance, input.transfer_account_id) {
            (0, _) => {}
            (_, None) => {
                return Err(BackendError::Conflict(
                    "Choose an account to move its balance to".into(),
                ));
            }
            (_, Some(other)) => {
                let is_open = self
                    .accounts
                    .iter()
                    .any(|account| account.id == other && !account.closed);
                if other == id || !is_open {
                    return Err(BackendError::invalid("Choose another open account"));
                }
                self.create_transaction(TransactionInput {
                    date: clock().today,
                    account_id: id.to_owned(),
                    payee_name: String::new(),
                    category_id: None,
                    amount: -balance,
                    notes: "Closing balance".into(),
                    cleared: true,
                    transfer_account_id: Some(other),
                    splits: Vec::new(),
                })?;
            }
        }
        self.set_closed(id, true)
    }

    pub fn reopen_account(&mut self, id: &str) -> Outcome {
        self.set_closed(id, false)
    }

    fn set_closed(&mut self, id: &str, closed: bool) -> Outcome {
        let row = self
            .accounts
            .iter_mut()
            .find(|account| account.id == id)
            .ok_or(BackendError::NotFound)?;
        row.closed = closed;
        Ok(())
    }
}

#[async_trait(?Send)]
impl AccountApi for FixtureBackend {
    async fn accounts(&self) -> Outcome<Vec<Account>> {
        self.look(|state| {
            // Looking at the accounts is what lets a requested sync pass.
            state.look_at_sync();
            Ok(state
                .accounts
                .iter()
                .map(|row| state.account(row))
                .collect())
        })
    }

    async fn create_account(&self, input: AccountInput) -> Outcome<Account> {
        self.write(|state| state.create_account(input))
    }

    async fn update_account(&self, id: &str, patch: AccountPatch) -> Outcome {
        self.write(|state| state.update_account(id, patch))
    }

    async fn close_account(&self, id: &str, input: CloseAccountInput) -> Outcome {
        self.write(|state| state.close_account(id, input))
    }

    async fn reopen_account(&self, id: &str) -> Outcome {
        self.write(|state| state.reopen_account(id))
    }

    async fn reconcile_account(&self, id: &str, input: ReconcileInput) -> Outcome<Reconciliation> {
        self.write(|state| state.reconcile_account(id, input))
    }

    async fn bank_connections(&self) -> Outcome<BankConnections> {
        self.read(|state| {
            Ok(BankConnections {
                enabled: self.has_features,
                connections: state.bank_connection_views(),
            })
        })
    }

    async fn connect_bank(&self, input: BankTokenInput) -> Outcome<BankConnection> {
        self.manage(|state| state.connect_bank(&input.setup_token))
    }

    async fn reconnect_bank(&self, connection_id: &str, input: BankTokenInput) -> Outcome {
        self.manage(|state| state.reconnect_bank(connection_id, &input.setup_token))
    }

    async fn disconnect_bank(&self, connection_id: &str) -> Outcome {
        self.manage(|state| state.disconnect_bank(connection_id))
    }

    async fn bank_accounts(&self, connection_id: &str) -> Outcome<ProviderAccounts> {
        if !self.has_features {
            return self.read(|_| {
                Ok(ProviderAccounts {
                    enabled: false,
                    accounts: Vec::new(),
                    waiting: false,
                    retry_after_secs: None,
                })
            });
        }
        self.ensure_signed_in()?;
        self.ensure_manager()?;
        self.read(|state| state.bank_accounts(connection_id))
    }

    async fn link_bank_account(
        &self,
        connection_id: &str,
        external_id: &str,
        input: BankLinkInput,
    ) -> Outcome {
        self.manage(|state| state.link_bank_account(connection_id, external_id, input))
    }

    async fn unlink_bank_account(&self, connection_id: &str, external_id: &str) -> Outcome {
        self.manage(|state| state.unlink_bank_account(connection_id, external_id))
    }

    async fn sync_bank(&self) -> Outcome<SyncRequest> {
        self.act(|state| Ok(state.sync_bank()))
    }

    async fn sync_bank_range(
        &self,
        connection_id: &str,
        input: BankRangeInput,
    ) -> Outcome<BankRangeSync> {
        self.manage(|state| state.sync_bank_range(connection_id, input))
    }

    async fn export_bank_range(
        &self,
        connection_id: &str,
        input: BankRangeExportInput,
    ) -> Outcome<BankRangeExport> {
        self.manage(|state| state.export_bank_range(connection_id, input))
    }
}
