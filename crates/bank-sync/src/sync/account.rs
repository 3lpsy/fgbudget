use chrono::{DateTime, NaiveDate, Utc};
use fgbudget_changes::Now;
use fgbudget_file_store::FileId;
use fgbudget_import::BankRow;
use fgbudget_merge::DistinctPairs;
use fgbudget_open_budgets::Lease;
use fgbudget_orm::{bank_account_link, file};
use fgbudget_simplefin::{Account, MappingOptions, map_account};
use fgbudget_writes::now_of;

use super::fetch::link_start;
use super::holds::Covered;
use super::load::load;
use super::outside::plainly_named;
use super::plan::plan;
use super::renumbered::renumbered;
use super::rows::bank_row;
use super::skips::{SkipReason, Skips};
use super::summary::SyncSummary;
use super::write::{join, write};
use crate::{BankSync, BankSyncError};

/// A bank account's rows as the import takes them, and those dated before the link's start,
/// which it never sees.
pub(crate) fn account_rows(
    link: &bank_account_link::Model,
    account: &Account,
) -> Result<(Vec<BankRow>, Skips), BankSyncError> {
    let mapped = map_account(account, MappingOptions::default())
        .map_err(|_| BankSyncError::Invalid("a bank transaction could not be read"))?;
    let start = link_start(link);
    let rows: Vec<BankRow> = mapped
        .iter()
        .filter(|row| start.is_none_or(|start| row.date >= start))
        .map(bank_row)
        .collect();
    let mut early = Skips::default();
    let left = mapped.len().saturating_sub(rows.len());
    early.add(
        SkipReason::BeforeStart,
        u32::try_from(left).unwrap_or(u32::MAX),
    );
    Ok((rows, early))
}

impl BankSync {
    /// One account's rows through upstream's import, then once per link the starting balance,
    /// under the file's lease but never while the bank is asked. `covered`, the first day
    /// asked for, lets missing holds retire. `false`: the bank's rows are stored ones under
    /// new ids, and nothing was written.
    pub(crate) async fn import_account(
        &self,
        file: &file::Model,
        file_id: &FileId,
        link: &bank_account_link::Model,
        (account, covered): (&Account, Option<NaiveDate>),
        summary: &mut SyncSummary,
        at: DateTime<Utc>,
    ) -> Result<bool, BankSyncError> {
        let (rows, early) = account_rows(link, account)?;
        summary.skip(early);
        // A balance that cannot be read waits for a sync that reports one.
        let opening = match link.starting_balance_at {
            None => account.balance.minor_units(2).ok(),
            Some(_) => None,
        };
        // An answer without rows still says which holds the bank no longer reports.
        if rows.is_empty() && opening.is_none() && covered.is_none() {
            return Ok(true);
        }
        let now = now_of(self.settings.timezone, at)?;
        let mut lease = self.budgets.lock(file_id).await;
        if !rows.is_empty() || covered.is_some() {
            let read = (rows.as_slice(), covered);
            let imported = self.import_rows(&mut lease, file, link, read, summary, (now, at));
            if !imported.await? {
                return Ok(false);
            }
        }
        if let Some(balance) = opening {
            self.open_balance(&mut lease, file, link, balance, summary, (now, at))
                .await?;
        }
        Ok(true)
    }

    /// The rows of one account through the plan, the writes, the joins and the transfer
    /// pairing, counted into `summary`. `false`: they are stored rows under new ids.
    pub(crate) async fn import_rows(
        &self,
        lease: &mut Lease<'_>,
        file: &file::Model,
        link: &bank_account_link::Model,
        (rows, covered): (&[BankRow], Option<NaiveDate>),
        summary: &mut SyncSummary,
        (now, at): (Now, DateTime<Utc>),
    ) -> Result<bool, BankSyncError> {
        let loaded = {
            let metadata = fgbudget_queries::recurring_items(&self.db, &file.id).await?;
            let budget = lease.budget(file, now.millis).await?;
            load(budget.db(), &link.account_id, &metadata).await?
        };
        let own = self.own_names(&file.id, &loaded.account_names).await?;
        let rows = plainly_named(rows, &own);
        let rows = rows.as_slice();
        // Before anything is written: rows matched by id alone must not arrive under new ids.
        if let Some(found) = renumbered(&loaded.existing, rows) {
            tracing::warn!(connection_id = %link.connection_id, reported = found.reported, renumbered = found.repeated, "bank rows came under new ids and were not imported");
            return Ok(false);
        }
        let covered = covered.map(|from| Covered {
            external_id: &link.external_id,
            from,
        });
        let read = (now.today, covered);
        let mut planned = plan(&loaded, &link.account_id, rows, &self.settings, read)
            .map_err(|_| BankSyncError::Invalid("the bank's rows could not be planned"))?;
        let mut written = write(lease, file, now, &planned).await?;
        let joins = std::mem::take(&mut planned.joins);
        join(&self.db, lease, file, (now, at), joins, &mut written).await?;
        let (linked, twins) = self
            .pair_transfers(lease, file, (now, at), &written.added)
            .await?;
        summary.transfers += linked;
        let absorbed = self
            .absorb_written_halves(lease, file, (now, at), &written.added)
            .await?;
        written.updated += absorbed;
        summary.unchanged += planned.unchanged;
        // The import drops a row the bank has not posted before it decides anything.
        if !self.settings.include_pending {
            let pending = rows.iter().filter(|row| !row.booked).count();
            let pending = u32::try_from(pending).unwrap_or(u32::MAX);
            planned.skipped.add(SkipReason::Pending, pending);
        }
        summary.skip(std::mem::take(&mut planned.skipped));
        summary.skip(std::mem::take(&mut written.skipped));
        summary.updated += written.updated;
        summary.dropped_holds += written.retired;
        summary.near_misses.extend(
            planned
                .near_misses
                .into_iter()
                .filter(|near| written.added.contains(&near.bank_transaction)),
        );
        summary.near_misses.extend(planned.repeats);
        summary.near_misses.extend(twins);
        // A pair a person called different is not reported again, however close it is.
        let distinct = DistinctPairs::load(&self.db, &file.id).await?;
        summary.near_misses.retain(|near| {
            !distinct.is_distinct(&near.bank_transaction, &near.entered_transaction)
        });
        summary.added.extend(written.added);
        Ok(true)
    }
}
