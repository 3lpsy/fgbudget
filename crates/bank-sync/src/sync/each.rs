use std::collections::HashSet;

use chrono::{DateTime, NaiveDate, Utc};
use fgbudget_orm::{bank_account_link, bank_connection};
use fgbudget_queries::{LinkReading, record_link_balance, record_link_institution};
use fgbudget_simplefin::AccountSet;
use fgbudget_writes::live_file;

use super::fresh::balance_date;
use super::renumbered::IDS_CHANGED;
use super::summary::SyncSummary;
use crate::{BankSync, BankSyncError, institution};

/// The budget accounts that hold a hold, and the first day the answer asked for when it may
/// be trusted to say that one is gone.
pub(crate) struct Watched {
    pub from: Option<NaiveDate>,
    pub accounts: HashSet<String>,
}

/// Whether the account imported since `before` had a row added or changed.
fn is_changed(summary: &SyncSummary, before: [u32; 4]) -> bool {
    let now = summary.mark();
    now[0] > before[0] || now[1] > before[1]
}

impl BankSync {
    /// Imports every linked account the answer holds. True when one was held back.
    pub(crate) async fn import_all(
        &self,
        connection: &bank_connection::Model,
        links: &[bank_account_link::Model],
        (set, watched): (&AccountSet, &Watched),
        summary: &mut SyncSummary,
        at: DateTime<Utc>,
    ) -> Result<bool, BankSyncError> {
        let mut held_back = false;
        let (file, file_id) = live_file(&self.db, &connection.file_id).await?;
        for link in links {
            let Some(account) = set
                .accounts
                .iter()
                .find(|account| account.id == link.external_id)
            else {
                summary
                    .notices
                    .push(format!("The bank did not report {}.", link.external_name));
                let before = summary.mark();
                summary.tally(&link.account_id, before, false);
                continue;
            };
            // Every sync reads it again, so a link made before it was kept gets one.
            if let Some(found) = institution::refreshed(link, account, &set.connections) {
                record_link_institution(&self.db, link.clone(), found).await?;
            }
            let before = summary.mark();
            let covered = watched
                .from
                .filter(|_| watched.accounts.contains(&link.account_id));
            let imported = self
                .import_account(&file, &file_id, link, (account, covered), summary, at)
                .await;
            let is_imported = matches!(imported, Ok(true));
            summary.tally(&link.account_id, before, is_imported);
            match imported {
                // Held back: the link is not marked synced, so the same days are asked again.
                Ok(false) => {
                    held_back = true;
                    let renamed = format!("{}: {IDS_CHANGED}", link.external_name);
                    summary.notices.push(renamed);
                }
                // The balance marks the link as synced, which moves its next start forward.
                Ok(true) => {
                    if let Ok(balance) = account.balance.minor_units(2) {
                        let reading = LinkReading {
                            balance,
                            balance_date: balance_date(account, at),
                            is_changed: is_changed(summary, before),
                        };
                        record_link_balance(&self.db, link.clone(), reading, at).await?;
                    }
                }
                Err(BankSyncError::NotFound(_) | BankSyncError::Invalid(_)) => {
                    summary.notices.push(format!(
                        "{} could not be imported into its budget account.",
                        link.external_name
                    ))
                }
                Err(error) => return Err(error),
            }
        }
        Ok(held_back)
    }
}
