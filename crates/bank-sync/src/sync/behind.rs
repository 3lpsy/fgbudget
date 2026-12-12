//! Accounts that are off from their bank's balance: what a lost row looks like. A sync reads
//! further back for them, and says so when that did not bring them level.

use std::collections::HashSet;

use chrono::{DateTime, Utc};
use fgbudget_actual_queries::account_standing;
use fgbudget_orm::bank_account_link;
use fgbudget_simplefin::AccountSet;
use fgbudget_writes::{live_file, millis_of};

use super::fetch::CATCH_UP_DAYS;
use super::summary::SyncSummary;
use crate::{BankSync, BankSyncError};

impl BankSync {
    /// The budget accounts of `said` whose cleared balance is not the bank's beside them.
    async fn off_balance(
        &self,
        file_id: &str,
        said: &[(&str, i64)],
        at: DateTime<Utc>,
    ) -> Result<HashSet<String>, BankSyncError> {
        let mut off = HashSet::new();
        if said.is_empty() {
            return Ok(off);
        }
        let (file, id) = live_file(&self.db, file_id).await?;
        let mut lease = self.budgets.lock(&id).await;
        let budget = lease.budget(&file, millis_of(at)).await?;
        for (account, balance) in said {
            if account_standing(budget.db(), account).await?.cleared != *balance {
                off.insert((*account).to_owned());
            }
        }
        Ok(off)
    }

    /// The linked accounts that do not hold what their bank said at the last sync. A link
    /// that has not synced is not one: it reads from its start anyway.
    pub(crate) async fn behind(
        &self,
        file_id: &str,
        links: &[bank_account_link::Model],
        at: DateTime<Utc>,
    ) -> Result<HashSet<String>, BankSyncError> {
        let said: Vec<(&str, i64)> = links
            .iter()
            .filter_map(|link| Some((link.account_id.as_str(), link.last_balance?)))
            .collect();
        self.off_balance(file_id, &said, at).await
    }

    /// A notice for each account that was behind and still is after the longer read, against
    /// the balance this answer reports. The notice names the account and no figure.
    pub(crate) async fn note_still_behind(
        &self,
        links: &[bank_account_link::Model],
        set: &AccountSet,
        behind: &HashSet<String>,
        summary: &mut SyncSummary,
        at: DateTime<Utc>,
    ) -> Result<(), BankSyncError> {
        let balance = |link: &bank_account_link::Model| {
            let account = set.accounts.iter().find(|one| one.id == link.external_id)?;
            account.balance.minor_units(2).ok()
        };
        let said: Vec<(&str, i64)> = links
            .iter()
            .filter(|link| behind.contains(&link.account_id))
            .filter_map(|link| Some((link.account_id.as_str(), balance(link)?)))
            .collect();
        let still = self.off_balance(&summary.file_id, &said, at).await?;
        for link in links.iter().filter(|link| still.contains(&link.account_id)) {
            summary.notices.push(format!(
                "{} still differs from the bank's balance after the last {CATCH_UP_DAYS} days \
                 were read again. A transaction may be missing: compare the account with the \
                 bank's own list.",
                link.external_name
            ));
        }
        Ok(())
    }
}
