use chrono::{DateTime, Utc};
use fgbudget_simplefin::Account;

use super::RangeInput;
use super::csv::csv;
use crate::sync::{Read, returned};
use crate::{BankSync, BankSyncError};

pub use fgbudget_bank_sync_api::RangeExport;

impl BankSync {
    /// Asks the bridge for exactly `input`'s days and answers its rows as they came, before
    /// any import logic. `include_pending` is for this read alone; None takes the setting.
    /// It writes nothing to the budget and nothing about the connection but the requests.
    pub async fn export_range(
        &self,
        file_id: &str,
        connection_id: &str,
        input: RangeInput,
        include_pending: Option<bool>,
        at: DateTime<Utc>,
    ) -> Result<RangeExport, BankSyncError> {
        let connection = self.connection_of(file_id, connection_id).await?;
        let range = self.range_of(&input, at)?;
        let links = self
            .chosen_links(&connection, input.account_ids.as_deref())
            .await?;
        let include_pending = include_pending.unwrap_or(self.settings.include_pending);
        let access = self.access_url(&connection)?;
        let query = self
            .sync_query(&links, range)
            .map_err(|error| BankSyncError::Unreachable(error.to_string()))?
            .with_pending(include_pending);
        let read = self.read_range(Read::ExportRange, &connection, &access, &query, &links, at);
        let set = read.await?;
        let is_chosen =
            |account: &&Account| links.iter().any(|link| link.external_id == account.id);
        let chosen: Vec<&Account> = set.accounts.iter().filter(is_chosen).collect();
        let notices = set.notices();
        let shown = notices.iter().filter(|notice| !notice.is_for_developers());
        Ok(RangeExport {
            include_pending,
            returned: returned(&links, &set),
            csv: csv(&chosen, &set.connections),
            notices: shown.map(|notice| notice.message.clone()).collect(),
        })
    }
}
