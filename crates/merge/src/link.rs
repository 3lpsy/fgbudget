use chrono::{DateTime, Utc};
use fgbudget_actual_queries::payees;
use fgbudget_changes::Now;
use fgbudget_merge_policy::{Leg, Limits, SNAPSHOT_VERSION, Snapshot, link};
use fgbudget_open_budgets::Lease;
use fgbudget_orm::file;
use fgbudget_orm::transaction_merge::Kind;

use crate::load::{Accounts, live_leg};
use crate::merge::write;
use crate::{MergeError, Merged, MergedBy};

/// Links a payment reported in both accounts as one transfer, under the file's lease in one
/// change. Both rows keep their amount, date, cleared state and bank identity. It is recorded
/// like a merge with `first_id` kept, so splitting apart either half makes both plain again.
pub async fn link_transfer(
    lease: &mut Lease<'_>,
    file: &file::Model,
    (now, at): (Now, DateTime<Utc>),
    pair: (&str, &str),
    by: &MergedBy,
    limits: &Limits,
) -> Result<Merged, MergeError> {
    let snapshot = planned_link(lease, file, now, pair, limits).await?;
    write(lease, file, now, at, snapshot, (Kind::Transfer, by)).await
}

/// What linking the two as one transfer would write, with nothing written. Refused exactly
/// as the link is.
pub async fn planned_link(
    lease: &mut Lease<'_>,
    file: &file::Model,
    now: Now,
    (first_id, second_id): (&str, &str),
    limits: &Limits,
) -> Result<Snapshot, MergeError> {
    let budget = lease.budget(file, now.millis).await?;
    let first = live_leg(budget.db(), first_id).await?;
    let second = live_leg(budget.db(), second_id).await?;
    assemble(budget.db(), first, second, limits).await
}

pub(crate) async fn assemble<C: sea_orm::ConnectionTrait>(
    budget: &C,
    first: Leg,
    second: Leg,
    limits: &Limits,
) -> Result<Snapshot, MergeError> {
    let accounts = Accounts::load(budget).await?;
    accounts.ensure_open(first.rows().chain(second.rows()))?;
    let all = payees(budget).await?;
    let standing_for = |account: &Option<String>| {
        let found = all
            .iter()
            .find(|payee| account.is_some() && payee.transfer_account == *account);
        found
            .map(|payee| payee.id.clone())
            .ok_or(MergeError::NotFound("transfer payee"))
    };
    let of_first = standing_for(&first.row.account)?;
    let of_second = standing_for(&second.row.account)?;
    let after = link(
        &first,
        &second,
        (of_first.as_str(), of_second.as_str()),
        &accounts.offbudget,
        limits,
    )?;
    Ok(Snapshot {
        version: SNAPSHOT_VERSION,
        kept: first,
        absorbed: second,
        absorbed_is_virtual: false,
        after,
    })
}
