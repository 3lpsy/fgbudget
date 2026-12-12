use std::collections::HashSet;

use chrono::{DateTime, Utc};
use fgbudget_changes::{Now, StoredTransaction, stored_transaction};
use fgbudget_merge::{
    Kind, Limits, MergeError, MergedBy, candidates, import_twins, link_transfer, merge_transactions,
};
use fgbudget_open_budgets::Lease;
use fgbudget_orm::file;
use fgbudget_queries::{list_bank_account_links, list_bank_connections};

use super::near::NearMiss;
use crate::{BankSync, BankSyncError};

/// A refusal of one pair: the pair is left as it is and the import goes on.
fn is_refusal(error: &MergeError) -> bool {
    matches!(
        error,
        MergeError::Refused(_)
            | MergeError::Invalid(_)
            | MergeError::NotFound(_)
            | MergeError::Conflict(_)
    )
}

fn is_bank(row: &StoredTransaction) -> bool {
    row.imported_id.as_deref().is_some_and(|id| !id.is_empty())
}

impl BankSync {
    /// The budget accounts of a file that any of its bank connections feeds.
    async fn fed_accounts(&self, file_id: &str) -> Result<HashSet<String>, BankSyncError> {
        let connections = list_bank_connections(&self.db, file_id).await?;
        let ids: Vec<String> = connections.into_iter().map(|found| found.id).collect();
        let links = list_bank_account_links(&self.db, &ids).await?;
        Ok(links.into_iter().map(|link| link.account_id).collect())
    }

    /// The names a file's own accounts go by: `budget` and what its banks call the accounts
    /// that feed them. A payee a bridge words as a transfer to anything else is somebody's.
    pub(crate) async fn own_names(
        &self,
        file_id: &str,
        budget: &[String],
    ) -> Result<Vec<String>, BankSyncError> {
        let connections = list_bank_connections(&self.db, file_id).await?;
        let ids: Vec<String> = connections.into_iter().map(|found| found.id).collect();
        let links = list_bank_account_links(&self.db, &ids).await?;
        let bank = links.into_iter().map(|link| link.external_name);
        Ok(budget.iter().cloned().chain(bank).collect())
    }

    /// A payment between two accounts arrives once from each bank. An added row and the exact
    /// opposite amount in another account within `transfer_days` are linked as one transfer
    /// when both came from a bank and nothing else fits either side; other such pairs go to a
    /// person. Returns how many pairs were linked.
    pub(crate) async fn pair_transfers(
        &self,
        lease: &mut Lease<'_>,
        file: &file::Model,
        (now, at): (Now, DateTime<Utc>),
        added: &[String],
    ) -> Result<(u32, Vec<NearMiss>), BankSyncError> {
        let days = self.settings.transfer_days;
        if added.is_empty() {
            return Ok((0, Vec::new()));
        }
        let fed = self.fed_accounts(&file.id).await?;
        let found = {
            let budget = lease.budget(file, now.millis).await?;
            import_twins(&self.db, budget.db(), &file.id, added, days, &fed).await?
        };
        let exact = Limits {
            tolerance_percent: 0,
            window_days: days,
        };
        let (mut linked, mut asked) = (0, Vec::new());
        for twin in found {
            let pair = (twin.id.as_str(), twin.twin_id.as_str());
            let made = match twin.is_certain {
                true => {
                    let when = (now, at);
                    let by = MergedBy::Import;
                    Some(link_transfer(lease, file, when, pair, &by, &exact).await)
                }
                false => None,
            };
            match made {
                Some(Ok(_)) => {
                    let ids = [twin.id.clone(), twin.twin_id.clone()];
                    fgbudget_queries::resolve_inbox_findings(
                        &self.db,
                        &file.id,
                        fgbudget_orm::inbox_item::Kind::Categorize,
                        &ids,
                        "stale",
                        at,
                    )
                    .await?;
                    linked += 1;
                }
                Some(Err(error)) if !is_refusal(&error) => return Err(error.into()),
                // A pair the link refuses (a closed account, a row locked meanwhile) and
                // one that is not certain are a person's to judge. The line says which.
                Some(Err(_)) | None => {
                    let reason = twin.doubt.unwrap_or("link_refused");
                    tracing::info!(
                        transaction_id = %twin.id,
                        twin_id = %twin.twin_id,
                        reason,
                        "a possible transfer was left for a person to judge"
                    );
                    asked.push(NearMiss {
                        bank_transaction: twin.id,
                        entered_transaction: twin.twin_id,
                        is_transfer: true,
                    });
                }
            }
        }
        Ok((linked, asked))
    }

    /// A rule that names a transfer payee makes an added row a transfer and writes its other
    /// half into the other account. When that account's bank row was imported before, the
    /// budget holds the payment there twice: the one bank row with the same amount within
    /// `transfer_days` absorbs the written half, as a merge. Returns how many were merged.
    pub(crate) async fn absorb_written_halves(
        &self,
        lease: &mut Lease<'_>,
        file: &file::Model,
        (now, at): (Now, DateTime<Utc>),
        added: &[String],
    ) -> Result<u32, BankSyncError> {
        let exact = Limits {
            tolerance_percent: 0,
            window_days: self.settings.transfer_days,
        };
        let mut merged = 0;
        for id in added {
            let pair = {
                let budget = lease.budget(file, now.millis).await?;
                let db = budget.db();
                let row = stored_transaction(db, id).await?;
                let half = match row.and_then(|row| row.transfer_id) {
                    Some(half) => stored_transaction(db, &half).await?,
                    None => None,
                };
                let is_written =
                    |half: &StoredTransaction| !half.tombstone && !half.is_child && !is_bank(half);
                let Some(half) = half.filter(is_written) else {
                    continue;
                };
                let offers = match candidates(&self.db, db, &file.id, &half.id, &exact).await {
                    Ok(offers) => offers,
                    Err(error) if is_refusal(&error) => continue,
                    Err(error) => return Err(error.into()),
                };
                let mut twins = Vec::new();
                for offer in offers {
                    let is_same = !offer.is_counterpart && offer.link == Kind::Merge;
                    let found = match is_same {
                        true => stored_transaction(db, &offer.id).await?,
                        false => None,
                    };
                    let is_plain_bank = |row: &StoredTransaction| {
                        is_bank(row) && row.transfer_id.is_none() && !row.is_parent
                    };
                    twins.extend(found.filter(is_plain_bank).map(|row| row.id));
                }
                match twins.as_slice() {
                    [bank] => (bank.clone(), half.id),
                    _ => continue,
                }
            };
            let by = MergedBy::Import;
            let pair = (pair.0.as_str(), pair.1.as_str());
            match merge_transactions(lease, file, now, at, pair, &by).await {
                Ok(_) => merged += 1,
                Err(error) if is_refusal(&error) => {}
                Err(error) => return Err(error.into()),
            }
        }
        Ok(merged)
    }
}
