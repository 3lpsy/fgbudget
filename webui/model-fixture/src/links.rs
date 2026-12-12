//! Bank connections: claimed from a setup token, their accounts linked, unlinked and forgotten.
use crate::seed::clock;
use crate::seed_bank::{institution_domain, new_bank_accounts};
use crate::state::{ConnectionRow, Outcome, State};
use crate::sync::{DAY_SECS, SPENT_WAIT_SECS};
use fgbudget_webui_model::{
    BackendError, BankConnection, BankLinkInput, Date, ProviderAccount, ProviderAccounts, SyncState,
};

/// The most connections one budget may hold: the server's `bank_sync.max_connections` default.
const MAX_CONNECTIONS: usize = 20;
/// How far back a link starts when no day is given.
const FIRST_SYNC_DAYS: i64 = 90;

impl State {
    fn ensure_connection(&self, connection_id: &str) -> Outcome {
        if self.connections.iter().any(|c| c.id == connection_id) {
            Ok(())
        } else {
            Err(BackendError::NotFound)
        }
    }

    fn set_account_connection(&mut self, account_id: &str, connection_id: Option<&str>) {
        if let Some(account) = self.accounts.iter_mut().find(|a| a.id == account_id) {
            account.connection_id = connection_id.map(Into::into);
        }
    }

    /// A token with `used` in it stands for one the bridge refuses, and one with `busy` for a
    /// claim that spends the bridge's last request of the day, so a journey can meet both.
    pub fn connect_bank(&mut self, setup_token: &str) -> Outcome<BankConnection> {
        let token = setup_token.trim();
        if token.len() < 8 {
            return Err(BackendError::invalid("Paste the whole setup token"));
        }
        if token.contains("used") {
            return Err(BackendError::invalid(
                "The bank bridge refused that setup token. It may have been used already.",
            ));
        }
        if self.connections.len() >= MAX_CONNECTIONS {
            return Err(BackendError::invalid(
                "This budget holds as many bank connections as the server allows",
            ));
        }
        self.is_bridge_spent |= token.contains("busy");
        let id = self.new_id("conn");
        self.connections.push(ConnectionRow {
            id: id.clone(),
            institution: "Bank".into(),
            state: SyncState::Ok,
            last_sync_at: None,
            message: None,
            // The claim is the day's first request.
            requests_used: 1,
            request_frees_at: Some(clock().now + DAY_SECS),
        });
        self.bank_accounts.extend(new_bank_accounts(&id));
        self.bank_connection_views()
            .into_iter()
            .find(|connection| connection.id == id)
            .ok_or(BackendError::NotFound)
    }

    pub fn disconnect_bank(&mut self, connection_id: &str) -> Outcome {
        self.ensure_connection(connection_id)?;
        self.connections.retain(|c| c.id != connection_id);
        self.bank_accounts
            .retain(|row| row.connection_id != connection_id);
        for account in &mut self.accounts {
            if account.connection_id.as_deref() == Some(connection_id) {
                account.connection_id = None;
            }
        }
        Ok(())
    }

    pub fn bank_accounts(&self, connection_id: &str) -> Outcome<ProviderAccounts> {
        self.ensure_connection(connection_id)?;
        if self.is_bridge_spent {
            return Ok(ProviderAccounts {
                enabled: true,
                accounts: Vec::new(),
                waiting: true,
                retry_after_secs: Some(SPENT_WAIT_SECS),
            });
        }
        let accounts = self
            .bank_accounts
            .iter()
            .filter(|row| row.connection_id == connection_id)
            .map(|row| ProviderAccount {
                external_id: row.external_id.clone(),
                name: row.name.clone(),
                institution: row.institution.clone(),
                institution_domain: row.institution.as_deref().and_then(institution_domain),
                currency: "USD".into(),
                balance: row.balance,
                account_id: row.account_id.clone(),
                sync_start: row.sync_start,
            })
            .collect();
        Ok(ProviderAccounts {
            enabled: true,
            accounts,
            waiting: false,
            retry_after_secs: None,
        })
    }

    fn ensure_linkable(&self, connection_id: &str, external_id: &str, account_id: &str) -> Outcome {
        let is_open = self
            .accounts
            .iter()
            .any(|account| account.id == account_id && !account.closed);
        if !is_open {
            return Err(BackendError::NotFound);
        }
        let is_fed = self.bank_accounts.iter().any(|row| {
            row.connection_id == connection_id
                && row.external_id != external_id
                && row.account_id.as_deref() == Some(account_id)
        });
        if is_fed {
            return Err(BackendError::invalid(
                "Another account of this bank already feeds that account",
            ));
        }
        Ok(())
    }

    pub fn link_bank_account(
        &mut self,
        connection_id: &str,
        external_id: &str,
        input: BankLinkInput,
    ) -> Outcome {
        self.ensure_connection(connection_id)?;
        let today = clock().today;
        let name_length = input.external_name.trim().chars().count();
        if name_length == 0 || name_length > 255 {
            return Err(BackendError::invalid("Name the bank's account"));
        }
        if input.sync_start.is_some_and(|start| start > today) {
            return Err(BackendError::invalid(
                "The first day cannot be in the future",
            ));
        }
        self.ensure_linkable(connection_id, external_id, &input.account_id)?;
        let start: Date = input
            .sync_start
            .unwrap_or_else(|| Date::from_days(today.days() - FIRST_SYNC_DAYS));
        let row = self
            .bank_accounts
            .iter_mut()
            .find(|row| row.connection_id == connection_id && row.external_id == external_id)
            .ok_or(BackendError::NotFound)?;
        let before = row.account_id.replace(input.account_id.clone());
        row.sync_start = Some(start);
        if let Some(before) = before.filter(|before| *before != input.account_id) {
            self.set_account_connection(&before, None);
        }
        self.set_account_connection(&input.account_id, Some(connection_id));
        Ok(())
    }

    pub fn unlink_bank_account(&mut self, connection_id: &str, external_id: &str) -> Outcome {
        let row = self
            .bank_accounts
            .iter_mut()
            .find(|row| row.connection_id == connection_id && row.external_id == external_id)
            .ok_or(BackendError::NotFound)?;
        let account_id = row.account_id.take().ok_or(BackendError::NotFound)?;
        row.sync_start = None;
        self.set_account_connection(&account_id, None);
        Ok(())
    }
}
