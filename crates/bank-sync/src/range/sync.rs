use chrono::{DateTime, Utc};
use fgbudget_bank_sync_api::{RangeAccount, RangeSynced};
use fgbudget_file_store::FileId;
use fgbudget_orm::{bank_account_link, file};
use fgbudget_simplefin::{Account, DateRange};
use fgbudget_writes::{live_file, now_of};

use super::RangeInput;
use crate::sync::{
    IDS_CHANGED, Read, Returned, SyncSummary, account_rows, is_every_account_renamed, returned,
};
use crate::{BankSync, BankSyncError};

/// What a sync of a named range did: the import's summary, with one result per chosen
/// account, beside what the bridge returned for each.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RangeSync {
    pub summary: SyncSummary,
    /// In the order of `summary.accounts`.
    pub returned: Vec<Returned>,
}

impl RangeSync {
    /// The sync as the HTTP layer answers it, with the inbox duplicates it opened.
    pub fn synced(self, duplicates: u32) -> RangeSynced {
        let results = self.summary.accounts.into_iter().zip(self.returned);
        let accounts = results.map(|(result, returned)| RangeAccount {
            returned,
            added: result.added,
            updated: result.updated,
            unchanged: result.unchanged,
            skipped: result.skipped,
            skips: result
                .skips
                .iter()
                .map(|(reason, count)| (reason.as_str(), count))
                .collect(),
            is_imported: result.is_imported,
        });
        RangeSynced {
            accounts: accounts.collect(),
            transfers: self.summary.transfers,
            notices: self.summary.notices,
            duplicates,
        }
    }
}

impl BankSync {
    /// Asks the bridge for exactly `input`'s days and imports them as a sync does: matched by
    /// the bank's ids, paired, ruled and summarized. It writes no starting balance and leaves
    /// the connection's status and each link's last sync alone, so the next scheduled sync
    /// asks for what it would have.
    pub async fn sync_range(
        &self,
        file_id: &str,
        connection_id: &str,
        input: RangeInput,
        at: DateTime<Utc>,
    ) -> Result<RangeSync, BankSyncError> {
        let connection = self.connection_of(file_id, connection_id).await?;
        let range = self.range_of(&input, at)?;
        let _syncing = self.begin_sync(&connection.id)?;
        let mut summary = SyncSummary::new(&connection.id, &connection.file_id);
        let links = self
            .chosen_links(&connection, input.account_ids.as_deref())
            .await?;
        let links = self.open_links(links, &mut summary, at).await?;
        if links.is_empty() {
            return Err(BankSyncError::Invalid(
                "every chosen account is closed in the budget",
            ));
        }
        let access = self.access_url(&connection)?;
        let query = self
            .sync_query(&links, range)
            .map_err(|error| BankSyncError::Unreachable(error.to_string()))?;
        let read = self.read_range(Read::SyncRange, &connection, &access, &query, &links, at);
        let set = read.await?;
        summary.upstream_codes = set.codes().into_iter().map(str::to_owned).collect();
        let notices = set.notices();
        let shown = notices.iter().filter(|notice| !notice.is_for_developers());
        summary
            .notices
            .extend(shown.map(|notice| notice.message.clone()));
        if is_every_account_renamed(&links, &set.accounts) {
            return Err(BankSyncError::Invalid(IDS_CHANGED));
        }
        let (file, id) = live_file(&self.db, &connection.file_id).await?;
        for link in &links {
            let account = set.accounts.iter().find(|one| one.id == link.external_id);
            let before = summary.mark();
            let is_imported = match account {
                Some(account) => {
                    let imported = self.import_range(&file, &id, link, account, &mut summary, at);
                    let imported = imported.await;
                    range_outcome(link, imported, &mut summary)?
                }
                None => {
                    let missing = format!("The bank did not report {}.", link.external_name);
                    summary.notices.push(missing);
                    false
                }
            };
            summary.tally(&link.account_id, before, is_imported);
        }
        log(&summary, range);
        Ok(RangeSync {
            returned: returned(&links, &set),
            summary,
        })
    }

    /// One account's rows through the import a sync uses, and nothing else of a sync.
    async fn import_range(
        &self,
        file: &file::Model,
        file_id: &FileId,
        link: &bank_account_link::Model,
        account: &Account,
        summary: &mut SyncSummary,
        at: DateTime<Utc>,
    ) -> Result<bool, BankSyncError> {
        let (rows, early) = account_rows(link, account)?;
        summary.skip(early);
        if rows.is_empty() {
            return Ok(true);
        }
        let now = now_of(self.settings.timezone, at)?;
        let mut lease = self.budgets.lock(file_id).await;
        self.import_rows(&mut lease, file, link, (&rows, None), summary, (now, at))
            .await
    }
}

/// Whether one account's rows were imported, with a notice when they were not. An error
/// the server itself made is passed on.
fn range_outcome(
    link: &bank_account_link::Model,
    imported: Result<bool, BankSyncError>,
    summary: &mut SyncSummary,
) -> Result<bool, BankSyncError> {
    match imported {
        Ok(true) => Ok(true),
        Ok(false) => {
            let renamed = format!("{}: {IDS_CHANGED}", link.external_name);
            summary.notices.push(renamed);
            Ok(false)
        }
        Err(BankSyncError::NotFound(_) | BankSyncError::Invalid(_)) => {
            summary.notices.push(format!(
                "{} could not be imported into its budget account.",
                link.external_name
            ));
            Ok(false)
        }
        Err(error) => Err(error),
    }
}

/// The one line a range sync leaves. Ids, days and counts only.
fn log(summary: &SyncSummary, range: DateRange) {
    let day = |seconds: i64| {
        DateTime::from_timestamp(seconds, 0)
            .map(|time| time.date_naive().to_string())
            .unwrap_or_default()
    };
    tracing::info!(
        connection_id = %summary.connection_id,
        range_from = %day(range.start()),
        range_until = %day(range.end()),
        added = summary.added.len(),
        updated = summary.updated,
        unchanged = summary.unchanged,
        skipped = summary.skipped,
        transfers = summary.transfers,
        duplicates = summary.near_misses.len(),
        notices = summary.notices.len(),
        results = summary.results(),
        upstream_codes = summary.upstream_codes.join(" "),
        "bank range sync finished"
    );
}
