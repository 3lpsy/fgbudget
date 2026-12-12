use chrono::{DateTime, Utc};
use fgbudget_actual_queries::category_groups;
use fgbudget_changes::{Now, StoredTransaction, new_id};
use fgbudget_merge_policy::{Leg, Limits};
use fgbudget_open_budgets::Lease;
use fgbudget_orm::{DbConnection, file};
use sea_orm::ConnectionTrait;

use crate::link::assemble;
use crate::load::{Accounts, live_leg};
use crate::merge::write;
use crate::{Kind, MergeError, MergedBy, transfer_candidates};

pub struct TransferChoice<'a> {
    pub account: &'a str,
    pub other: Option<&'a str>,
    pub category: Option<&'a str>,
}

/// Create the missing peer only when no eligible imported or manual row exists in its account.
pub async fn confirm_transfer(
    db: &DbConnection,
    lease: &mut Lease<'_>,
    file: &file::Model,
    (now, at): (Now, DateTime<Utc>),
    (id, choice): (&str, TransferChoice<'_>),
    by: &MergedBy,
    window_days: u32,
) -> Result<(), MergeError> {
    let budget = lease.budget(file, now.millis).await?;
    let live = budget.db();
    let first = live_leg(live, id).await?;
    let accounts = Accounts::load(live).await?;
    accounts.ensure_open(first.rows())?;
    if !accounts.is_open(Some(choice.account)) {
        return Err(MergeError::Conflict("the other account must be open"));
    }
    if first.row.account.as_deref() == Some(choice.account) {
        return Err(MergeError::Invalid("choose a different account"));
    }
    if let Some(other) = &first.other_half {
        if other.account.as_deref() == Some(choice.account)
            && choice.other.is_none_or(|id| id == other.id)
            && other.transfer_id.as_deref() == Some(id)
        {
            return Ok(());
        }
        return Err(MergeError::Conflict(
            "the transaction already belongs to another transfer",
        ));
    }
    let second = if let Some(id) = choice.other {
        let row = live_leg(live, id).await?;
        if row.row.account.as_deref() != Some(choice.account) {
            return Err(MergeError::Invalid(
                "the selected transaction belongs to a different account",
            ));
        }
        row
    } else {
        let offers =
            transfer_candidates(db, live, &file.id, id, window_days, Some(choice.account)).await?;
        if !offers.is_empty() {
            return Err(MergeError::Conflict(
                "choose the matching transaction in this account",
            ));
        }
        let amount = first
            .row
            .amount
            .checked_neg()
            .ok_or(MergeError::Invalid("amount out of range"))?;
        Leg {
            row: StoredTransaction {
                id: new_id(),
                account: Some(choice.account.into()),
                date: first.row.date,
                amount,
                sort_order: Some(now.sort_order()),
                ..Default::default()
            },
            ..Default::default()
        }
    };
    let mut snapshot = assemble(
        live,
        first,
        second,
        &Limits {
            tolerance_percent: 0,
            window_days,
        },
    )
    .await?;
    snapshot.absorbed_is_virtual = choice.other.is_none();
    let off = |r: &StoredTransaction| {
        r.account
            .as_ref()
            .is_some_and(|id| accounts.offbudget.contains(id))
    };
    if off(&snapshot.kept.row) != off(&snapshot.absorbed.row) {
        let on = snapshot
            .after
            .iter_mut()
            .find(|r| !off(r))
            .ok_or(MergeError::Snapshot)?;
        if let Some(category) = choice.category {
            ensure_category(live, category).await?;
            on.category = Some(category.into());
        } else if on.category.is_none() {
            return Err(MergeError::Invalid(
                "choose a category for the on-budget side of this transfer",
            ));
        }
    } else if choice.category.is_some() {
        return Err(MergeError::Invalid("this transfer does not use a category"));
    }
    write(lease, file, now, at, snapshot, (Kind::Transfer, by)).await?;
    Ok(())
}

async fn ensure_category<C: ConnectionTrait>(budget: &C, id: &str) -> Result<(), MergeError> {
    if category_groups(budget)
        .await?
        .iter()
        .any(|g| !g.hidden && g.categories.iter().any(|c| !c.hidden && c.id == id))
    {
        Ok(())
    } else {
        Err(MergeError::NotFound("category"))
    }
}

/// A bank reporting the counterpart the user already authorized completes that row in place.
/// The original transfer remains the single undo action and only this side receives bank fields.
pub(crate) async fn attach_payment(
    db: &DbConnection,
    lease: &mut Lease<'_>,
    file: &file::Model,
    now: Now,
    kept: &Leg,
    incoming: &StoredTransaction,
) -> Result<Option<crate::Merged>, MergeError> {
    let Some(source) = &kept.other_half else {
        return Ok(None);
    };
    if kept.row.imported_id.is_some()
        || incoming.imported_id.is_none()
        || source.transfer_id.as_deref() != Some(kept.row.id.as_str())
    {
        return Ok(None);
    }
    let records = fgbudget_queries::list_merges_into(db, &file.id, &source.id).await?;
    let Some(record) = records
        .into_iter()
        .find(|r| Kind::parse(&r.kind) == Some(Kind::Transfer) && r.absorbed_id == kept.row.id)
    else {
        return Ok(None);
    };
    let snapshot: fgbudget_merge_policy::Snapshot =
        serde_json::from_str(&record.snapshot).map_err(|_| MergeError::Snapshot)?;
    if !snapshot.absorbed_is_virtual {
        return Ok(None);
    }
    if kept.is_locked()
        || incoming.account != kept.row.account
        || incoming.amount != kept.row.amount
    {
        return Err(MergeError::Conflict(
            "the expected transfer half changed before import",
        ));
    }
    let budget = lease.budget(file, now.millis).await?;
    Accounts::load(budget.db())
        .await?
        .ensure_open(kept.rows())?;
    let mut row = kept.row.clone();
    row.imported_id = incoming.imported_id.clone();
    row.imported_payee = incoming.imported_payee.clone();
    row.raw_synced_data = incoming.raw_synced_data.clone();
    row.date = incoming.date;
    row.cleared = incoming.cleared;
    if row.notes.is_none() {
        row.notes = incoming.notes.clone()
    }
    crate::merge::put_all(lease, file, now, &[row], None).await?;
    Ok(Some(crate::Merged {
        merge_id: record.id,
        kept_id: record.kept_id,
        absorbed_id: record.absorbed_id,
    }))
}
