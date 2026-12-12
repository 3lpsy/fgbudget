use std::time::Duration;

use chrono::{DateTime, Utc};
use fgbudget_simplefin::AccountsQuery;

use super::{AskError, Share};
use crate::{BankSync, BankSyncError, ProviderAccount, institution};

impl BankSync {
    /// The accounts the bank offers, balances only, for the screen that links accounts. A
    /// list read in the last five minutes is answered from memory; otherwise it is one request
    /// to the bridge, and `RequestLimit` when the connection has used its day of them. A
    /// person waits on it, so the bridge is given `Settings::accounts_timeout` and no longer.
    pub async fn provider_accounts(
        &self,
        file_id: &str,
        connection_id: &str,
        at: DateTime<Utc>,
    ) -> Result<Vec<ProviderAccount>, BankSyncError> {
        let within = Some(self.settings.accounts_timeout);
        self.offered(file_id, connection_id, Share::Whole, within, at)
            .await
    }

    pub(crate) async fn offered(
        &self,
        file_id: &str,
        connection_id: &str,
        share: Share,
        within: Option<Duration>,
        at: DateTime<Utc>,
    ) -> Result<Vec<ProviderAccount>, BankSyncError> {
        let row = self.connection_of(file_id, connection_id).await?;
        let ttl_secs = self.settings.accounts_cache_secs;
        if let Some(listed) = self.offers.get(&row.id, ttl_secs, at) {
            return Ok(listed);
        }
        let access = self.access_url(&row)?;
        let mut query = AccountsQuery::balances();
        if let Some(version) = self.settings.protocol_version {
            query = query.with_version(version);
        }
        let asked = self.ask(&row.id, &access, &query, share, within, at).await;
        let set = asked.map_err(|error| match error {
            AskError::Server(error) => *error,
            AskError::Bridge(error) => BankSyncError::Unreachable(error.to_string()),
        })?;
        let connections = set.connections;
        let accounts: Vec<ProviderAccount> = set
            .accounts
            .into_iter()
            .map(|account| ProviderAccount {
                balance: account.balance.minor_units(2).ok(),
                institution: institution::of_account(&account, &connections),
                external_id: account.id,
                name: account.name,
                currency: account.currency,
            })
            .collect();
        self.offers.put(&row.id, at, accounts.clone());
        Ok(accounts)
    }
}
