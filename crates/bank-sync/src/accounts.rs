use chrono::{DateTime, Days, Utc};
use fgbudget_actual_queries::accounts;
use fgbudget_queries::{
    NewBankAccountLink, QueryError, delete_bank_account_link, upsert_bank_account_link,
};
use fgbudget_writes::{live_file, local_day, millis_of};

use crate::{BankSync, BankSyncError};

pub use fgbudget_bank_sync_api::{LinkInput, ProviderAccount};

impl BankSync {
    /// Links an account at the bank to an open budget account of the file, or moves the link.
    pub async fn link_account(
        &self,
        file_id: &str,
        connection_id: &str,
        input: LinkInput,
        at: DateTime<Utc>,
    ) -> Result<(), BankSyncError> {
        let row = self.connection_of(file_id, connection_id).await?;
        let (file, id) = live_file(&self.db, file_id).await?;
        let is_open = {
            let mut lease = self.budgets.lock(&id).await;
            let budget = lease.budget(&file, millis_of(at)).await?;
            accounts(budget.db())
                .await?
                .iter()
                .any(|account| account.id == input.account_id && !account.closed)
        };
        if !is_open {
            return Err(BankSyncError::NotFound("open budget account"));
        }
        let today = local_day(self.settings.timezone, at);
        let default_start = today
            .checked_sub_days(Days::new(u64::from(self.settings.first_sync_days)))
            .unwrap_or(today);
        let start = input.sync_start.unwrap_or(default_start);
        if start > today {
            return Err(BankSyncError::Invalid(
                "sync start must not be in the future",
            ));
        }
        // Known when the linking screen listed the bank's accounts just now; else the first
        // sync stores it.
        let listed = self
            .offers
            .get(&row.id, self.settings.accounts_cache_secs, at)
            .unwrap_or_default();
        let offered = listed
            .into_iter()
            .find(|account| account.external_id == input.external_id);
        let new = NewBankAccountLink {
            institution: offered.and_then(|account| account.institution),
            connection_id: row.id,
            external_id: input.external_id,
            external_name: input.external_name,
            account_id: input.account_id,
            sync_start: start.format("%Y-%m-%d").to_string(),
        };
        match upsert_bank_account_link(&self.db, new, at).await {
            Ok(_) => Ok(()),
            Err(QueryError::Exists) => Err(BankSyncError::Invalid(
                "the budget account is already linked on this connection",
            )),
            Err(error) => Err(error.into()),
        }
    }

    /// Stops feeding a budget account. Its transactions stay.
    pub async fn unlink_account(
        &self,
        file_id: &str,
        connection_id: &str,
        external_id: &str,
    ) -> Result<(), BankSyncError> {
        let row = self.connection_of(file_id, connection_id).await?;
        if delete_bank_account_link(&self.db, &row.id, external_id).await? {
            Ok(())
        } else {
            Err(BankSyncError::NotFound("account link"))
        }
    }
}
