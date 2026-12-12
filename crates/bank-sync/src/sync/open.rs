use std::collections::HashSet;

use chrono::{DateTime, Utc};
use fgbudget_actual_queries::accounts;
use fgbudget_orm::bank_account_link;
use fgbudget_writes::{live_file, millis_of};

use super::summary::SyncSummary;
use crate::{BankSync, BankSyncError};

impl BankSync {
    /// The links whose budget account is open. A closed or deleted account is not synced, as
    /// upstream skips it, so its link neither spends requests nor holds the window of the
    /// others at its last sync. Each one left out is a notice of the summary.
    pub(crate) async fn open_links(
        &self,
        links: Vec<bank_account_link::Model>,
        summary: &mut SyncSummary,
        at: DateTime<Utc>,
    ) -> Result<Vec<bank_account_link::Model>, BankSyncError> {
        let (file, id) = live_file(&self.db, &summary.file_id).await?;
        let open: HashSet<String> = {
            let mut lease = self.budgets.lock(&id).await;
            let budget = lease.budget(&file, millis_of(at)).await?;
            let all = accounts(budget.db()).await?;
            let open = all.into_iter().filter(|account| !account.closed);
            open.map(|account| account.id).collect()
        };
        let (kept, left): (Vec<_>, Vec<_>) = links
            .into_iter()
            .partition(|link| open.contains(&link.account_id));
        for link in &left {
            summary.notices.push(format!(
                "{} is linked to a closed account and was not synced.",
                link.external_name
            ));
        }
        Ok(kept)
    }
}
