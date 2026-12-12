use std::collections::HashSet;

use fgbudget_changes::{StoredTransaction, stored_between, stored_on_days, stored_transaction};
use fgbudget_merge_policy::{Limits, is_plain, is_transfer_payee, is_transfer_text, twins, window};
use fgbudget_orm::DbConnection;
use sea_orm::ConnectionTrait;

use crate::load::Accounts;
use crate::{DistinctPairs, MergeError};

/// What an import found for a bank row it added: the row of another account that may be the
/// other half of one transfer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Twin {
    pub id: String,
    pub twin_id: String,
    /// Nothing else fits on either side, both amounts are the same and both rows came from
    /// a bank into bank-linked accounts: the import links the two without asking.
    pub is_certain: bool,
    /// Why the pair is not certain, as a short code for a log line.
    pub doubt: Option<&'static str>,
}

/// The live whole rows of the open accounts other than the target's, within `days` of it.
pub(crate) async fn rows_around<C: ConnectionTrait>(
    budget: &C,
    accounts: &Accounts,
    target: &StoredTransaction,
    days: u32,
) -> Result<Vec<StoredTransaction>, MergeError> {
    let Some((from, to)) = target.date.and_then(|date| window(date, days)) else {
        return Ok(Vec::new());
    };
    let mut rows = stored_on_days(budget, from, to).await?;
    rows.retain(|row| row.account != target.account && accounts.is_open(row.account.as_deref()));
    Ok(rows)
}

fn is_bank(row: &StoredTransaction) -> bool {
    row.imported_id.as_deref().is_some_and(|id| !id.is_empty())
}

/// An unimported transfer leg in the same account may be waiting for this exact bank row.
async fn awaiting_peer<C: ConnectionTrait>(
    budget: &C,
    row: &StoredTransaction,
    days: u32,
) -> Result<bool, MergeError> {
    let Some((from, to)) = row.date.and_then(|date| window(date, days)) else {
        return Ok(false);
    };
    let account = row
        .account
        .as_deref()
        .ok_or(MergeError::NotFound("account"))?;
    let local = stored_between(budget, account, from, to).await?;
    Ok(local.iter().any(|other| {
        !other.tombstone
            && other.transfer_id.is_some()
            && other.imported_id.is_none()
            && other.amount == row.amount
    }))
}

/// For each of the rows an import added, the row of another open account with the opposite
/// amount within `days`, if there is one: the closest in days. `linked` are the budget
/// accounts a bank feeds. Pairs a person called different are never found.
pub async fn import_twins<C: ConnectionTrait>(
    db: &DbConnection,
    budget: &C,
    file_id: &str,
    added: &[String],
    days: u32,
    linked: &HashSet<String>,
) -> Result<Vec<Twin>, MergeError> {
    if added.is_empty() {
        return Ok(Vec::new());
    }
    let distinct = DistinctPairs::load(db, file_id).await?;
    let accounts = Accounts::load(budget).await?;
    let exact = Limits {
        tolerance_percent: 0,
        window_days: days,
    };
    let is_fed = |row: &StoredTransaction| {
        let account = row.account.as_deref();
        is_bank(row) && account.is_some_and(|account| linked.contains(account))
    };
    let mut found = Vec::new();
    for id in added {
        let Some(row) = stored_transaction(budget, id).await? else {
            continue;
        };
        if !is_plain(&row) || !accounts.is_open(row.account.as_deref()) {
            continue;
        }
        let rows = rows_around(budget, &accounts, &row, days).await?;
        let fits = twins(&row, &rows, |a, b| distinct.is_distinct(a, b), &exact, "");
        let Some(twin) = fits
            .first()
            .and_then(|fit| rows.iter().find(|row| row.id == fit.id))
        else {
            continue;
        };
        // What either bank wrote, as the payee or in its own text, which the notes keep.
        let payment_text = [&row, twin].iter().any(|r| {
            let payee = r.imported_payee.as_deref();
            let text = r.notes.as_deref();
            payee.is_some_and(|payee| is_transfer_payee(payee, &accounts.names))
                || text.is_some_and(is_transfer_text)
        });
        let on_boundary = accounts
            .offbudget
            .contains(row.account.as_deref().unwrap_or_default())
            != accounts
                .offbudget
                .contains(twin.account.as_deref().unwrap_or_default());
        let categorized = [&row, twin].iter().any(|r| {
            !accounts
                .offbudget
                .contains(r.account.as_deref().unwrap_or_default())
                && r.category.is_some()
        });
        let doubt = if fits.len() != 1 {
            Some("several_candidates")
        } else if !(is_fed(&row) && is_fed(twin)) {
            Some("not_from_a_bank")
        } else if !(row.cleared && twin.cleared) {
            Some("not_posted")
        } else if !payment_text {
            Some("no_transfer_wording")
        } else if on_boundary && !categorized {
            Some("budget_boundary")
        } else {
            None
        };
        // The dearer checks, only for a pair nothing has spoken against yet.
        let doubt = match doubt {
            Some(doubt) => Some(doubt),
            None => {
                let back = rows_around(budget, &accounts, twin, days).await?;
                let fits = twins(twin, &back, |a, b| distinct.is_distinct(a, b), &exact, "");
                if fits.len() != 1 {
                    Some("several_candidates")
                } else if awaiting_peer(budget, &row, days).await?
                    || awaiting_peer(budget, twin, days).await?
                {
                    Some("awaiting_transfer")
                } else {
                    None
                }
            }
        };
        found.push(Twin {
            id: row.id.clone(),
            twin_id: twin.id.clone(),
            is_certain: doubt.is_none(),
            doubt,
        });
    }
    Ok(found)
}
