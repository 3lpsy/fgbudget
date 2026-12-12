use chrono::{DateTime, Utc};
use fgbudget_changes::{
    ChangeError, Imported, Now, TRANSACTION_SORT_INCREMENT, TransactionEdit, add_transactions,
    create_payee, delete_transaction, edit_transaction, put_transaction, set_imported,
    stored_transaction,
};
use fgbudget_merge::{MergeError, merge_incoming};
use fgbudget_open_budgets::Lease;
use fgbudget_orm::{DbConnection, file};
use fgbudget_sync_core::Change;
use fgbudget_writes::apply_changes;
use sea_orm::ConnectionTrait;

use super::build::{Add, Edit};
use super::holds::Retired;
use super::join::Join;
use super::plan::Planned;
use super::skips::{SkipReason, Skips};
use crate::BankSyncError;

const CHUNK: usize = 500;

/// What a written plan did, by transaction.
#[derive(Default)]
pub(crate) struct Written {
    pub added: Vec<String>,
    pub updated: u32,
    pub skipped: Skips,
    /// Holds the bank dropped, deleted.
    pub retired: u32,
}

/// A refusal of one row: the row is left out and the import goes on.
pub(crate) fn is_refusal(error: &ChangeError) -> bool {
    matches!(
        error,
        ChangeError::Invalid(_) | ChangeError::NotFound(_) | ChangeError::Refused(_)
    )
}

fn raw_data(add: &Add) -> Result<Vec<Change>, ChangeError> {
    let imported = Imported {
        raw_synced_data: add.raw_synced_data.clone(),
        ..Imported::default()
    };
    set_imported(&add.new.id, &imported)
}

/// The inserts of one chunk, sorted below `now` in the plan's order. A chunk the budget
/// refuses is tried row by row, so one bad row costs only itself.
async fn add_chunk<C: ConnectionTrait>(
    db: &C,
    now: Now,
    adds: &[Add],
    written: &mut Written,
    changes: &mut Vec<Change>,
) -> Result<(), BankSyncError> {
    let new: Vec<_> = adds.iter().map(|add| add.new.clone()).collect();
    match add_transactions(db, now, &new).await {
        Ok(built) => {
            changes.extend(built);
            for add in adds {
                changes.extend(raw_data(add)?);
                written.added.push(add.new.id.clone());
            }
            return Ok(());
        }
        Err(error) if is_refusal(&error) => {}
        Err(error) => return Err(error.into()),
    }
    for (index, add) in adds.iter().enumerate() {
        let lower = (index as f64 * TRANSACTION_SORT_INCREMENT) as u64;
        let at = Now {
            millis: now.millis.saturating_sub(lower),
            ..now
        };
        match add_transactions(db, at, std::slice::from_ref(&add.new)).await {
            Ok(built) => {
                changes.extend(built);
                changes.extend(raw_data(add)?);
                written.added.push(add.new.id.clone());
            }
            Err(error) if is_refusal(&error) => written.skipped.add(SkipReason::Refused, 1),
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}

async fn edit_one<C: ConnectionTrait>(
    db: &C,
    now: Now,
    edit: &Edit,
) -> Result<Vec<Change>, ChangeError> {
    let mut changes = Vec::new();
    if edit.edit != TransactionEdit::default() {
        changes.extend(edit_transaction(db, now, &edit.id, &edit.edit).await?);
    }
    if let Some(schedule) = &edit.schedule {
        let links = [(edit.id.clone(), schedule.clone())];
        changes.extend(fgbudget_changes::link_schedules(db, &links).await?);
    }
    changes.extend(set_imported(&edit.id, &edit.imported)?);
    Ok(changes)
}

/// Deletes a dropped hold and marks it, so the same id reported again brings it back.
async fn retire_one<C: ConnectionTrait>(
    db: &C,
    hold: &Retired,
) -> Result<Vec<Change>, ChangeError> {
    let mut changes = delete_transaction(db, &hold.id).await?;
    let marked = Imported {
        raw_synced_data: Some(hold.raw_synced_data.clone()),
        ..Imported::default()
    };
    changes.extend(set_imported(&hold.id, &marked)?);
    Ok(changes)
}

/// Brings back the retired holds the plan edits, before the edits read them as live rows.
async fn revive(
    lease: &mut Lease<'_>,
    file: &file::Model,
    now: Now,
    planned: &Planned,
) -> Result<(), BankSyncError> {
    let mut changes = Vec::new();
    let budget = lease.budget(file, now.millis).await?;
    for edit in planned.edits.iter().filter(|edit| edit.is_revived) {
        if let Some(mut row) = stored_transaction(budget.db(), &edit.id).await? {
            row.tombstone = false;
            changes.extend(put_transaction(budget.db(), &row).await?);
        }
    }
    if !changes.is_empty() {
        apply_changes(lease, file, &changes, now.millis).await?;
    }
    Ok(())
}

/// Writes a plan through the one write path: the payees first, so the transactions that
/// carry them find them, then every insert and update in one emit.
pub(crate) async fn write(
    lease: &mut Lease<'_>,
    file: &file::Model,
    now: Now,
    planned: &Planned,
) -> Result<Written, BankSyncError> {
    let mut payees = Vec::new();
    for (id, name) in &planned.payees {
        // A name the budget refuses leaves its transactions without a payee.
        if let Ok(changes) = create_payee(id, name) {
            payees.extend(changes);
        }
    }
    apply_changes(lease, file, &payees, now.millis).await?;
    revive(lease, file, now, planned).await?;

    let mut written = Written::default();
    let mut changes = Vec::new();
    let budget = lease.budget(file, now.millis).await?;
    for (index, adds) in planned.adds.chunks(CHUNK).enumerate() {
        let lower = ((index * CHUNK) as f64 * TRANSACTION_SORT_INCREMENT) as u64;
        let at = Now {
            millis: now.millis.saturating_sub(lower),
            ..now
        };
        add_chunk(budget.db(), at, adds, &mut written, &mut changes).await?;
    }
    for edit in &planned.edits {
        match edit_one(budget.db(), now, edit).await {
            Ok(built) => {
                changes.extend(built);
                written.updated += 1;
            }
            Err(error) if is_refusal(&error) => written.skipped.add(SkipReason::Refused, 1),
            Err(error) => return Err(error.into()),
        }
    }
    for hold in &planned.retired {
        match retire_one(budget.db(), hold).await {
            Ok(built) => {
                changes.extend(built);
                written.retired += 1;
            }
            Err(error) if is_refusal(&error) => {}
            Err(error) => return Err(error.into()),
        }
    }
    apply_changes(lease, file, &changes, now.millis).await?;
    Ok(written)
}

/// Merges each first match through the one merge path, after the plan's own writes. A join
/// the merge refuses (a reconciled half, a closed account) is left out like a refused row.
pub(crate) async fn join(
    db: &DbConnection,
    lease: &mut Lease<'_>,
    file: &file::Model,
    (now, at): (Now, DateTime<Utc>),
    joins: Vec<Join>,
    written: &mut Written,
) -> Result<(), BankSyncError> {
    for join in joins {
        let made = merge_incoming(db, lease, file, now, at, &join.kept_id, join.incoming).await;
        match made {
            Ok(_) => written.updated += 1,
            Err(
                MergeError::Refused(_)
                | MergeError::Invalid(_)
                | MergeError::NotFound(_)
                | MergeError::Conflict(_),
            ) => written.skipped.add(SkipReason::MergeRefused, 1),
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}
