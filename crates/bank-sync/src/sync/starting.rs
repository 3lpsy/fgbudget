use chrono::{DateTime, Utc};
use fgbudget_actual_queries::account_standing;
use fgbudget_changes::{NewStartingBalance, Now, add_starting_balance, new_id};
use fgbudget_open_budgets::Lease;
use fgbudget_orm::{bank_account_link, file};
use fgbudget_queries::record_link_starting_balance;
use fgbudget_writes::{apply_changes, day_of};

use super::fetch::link_start;
use super::summary::SyncSummary;
use super::write::is_refusal;
use crate::{BankSync, BankSyncError};

/// What bringing one linked account to the bank's balance did. It happens once per link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartingBalance {
    /// The budget account.
    pub account_id: String,
    /// The transaction added. None when the account had a starting balance already, which
    /// is left as a person entered it, or when the balances agreed.
    pub transaction: Option<String>,
    /// What was added; with nothing added, the bank's balance minus the account's cleared one.
    pub amount: i64,
}

/// Minor units as a plain figure for a notice, such as `-12.34`.
fn figure(minor: i64) -> String {
    let sign = if minor < 0 { "-" } else { "" };
    let abs = minor.unsigned_abs();
    format!("{sign}{}.{:02}", abs / 100, abs % 100)
}

/// Adds the starting balance that makes the account's cleared balance the bank's, dated the
/// day before the oldest imported transaction, or the link's start when there is none.
/// The bank's balance is its posted one, so pending rows, imported uncleared, stay outside.
async fn settle(
    lease: &mut Lease<'_>,
    file: &file::Model,
    now: Now,
    link: &bank_account_link::Model,
    balance: i64,
) -> Result<StartingBalance, BankSyncError> {
    let budget = lease.budget(file, now.millis).await?;
    let standing = account_standing(budget.db(), &link.account_id).await?;
    let amount = balance.saturating_sub(standing.cleared);
    let mut settled = StartingBalance {
        account_id: link.account_id.clone(),
        transaction: None,
        amount,
    };
    if standing.has_starting_balance || amount == 0 {
        return Ok(settled);
    }
    let date = match (standing.oldest_imported, link_start(link)) {
        (Some(oldest), _) => oldest.add_days(-1)?,
        (None, Some(start)) => day_of(start)?,
        (None, None) => now.today,
    };
    let new = NewStartingBalance {
        id: new_id(),
        account: link.account_id.clone(),
        date,
        amount,
    };
    let changes = add_starting_balance(budget.db(), now, &new).await?;
    apply_changes(lease, file, &changes, now.millis).await?;
    settled.transaction = Some(new.id);
    Ok(settled)
}

impl BankSync {
    /// Brings a link's account to the bank's balance and marks the link, so it never happens
    /// twice. A balance the budget refuses is left for the next sync and said in a notice.
    pub(crate) async fn open_balance(
        &self,
        lease: &mut Lease<'_>,
        file: &file::Model,
        link: &bank_account_link::Model,
        balance: i64,
        summary: &mut SyncSummary,
        (now, at): (Now, DateTime<Utc>),
    ) -> Result<(), BankSyncError> {
        let settled = match settle(lease, file, now, link, balance).await {
            Ok(settled) => settled,
            Err(BankSyncError::Change(error)) if is_refusal(&error) => {
                summary.notices.push(format!(
                    "{} could not be given a starting balance.",
                    link.external_name
                ));
                return Ok(());
            }
            Err(error) => return Err(error),
        };
        record_link_starting_balance(&self.db, link.clone(), at).await?;
        if settled.transaction.is_none() && settled.amount != 0 {
            summary.notices.push(format!(
                "{} already had a starting balance, so none was added. The bank's balance is \
                 {} away from what the account has cleared.",
                link.external_name,
                figure(settled.amount)
            ));
        }
        summary.starting_balances.push(settled);
        Ok(())
    }
}
