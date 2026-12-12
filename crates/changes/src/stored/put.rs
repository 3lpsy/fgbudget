use fgbudget_sync_core::Change;
use fgbudget_sync_values::Value;
use sea_orm::ConnectionTrait;

use super::StoredTransaction;
use super::read::stored_transaction;
use crate::base::{
    ChangeError, Columns, ensure_amount, ensure_id, ensure_notes, flag, insert, int, number,
    opt_text, update,
};

const TABLE: &str = "transactions";
const MAX_IMPORTED_CHARS: usize = 512;
const MAX_RAW_BYTES: usize = 64 * 1024;
// Upstream refuses dates before 1995; a stored day is `YYYYMMDD`.
const DAYS: std::ops::RangeInclusive<i64> = 19_950_101..=99_991_231;

fn validate(row: &StoredTransaction) -> Result<(), ChangeError> {
    ensure_id(&row.id)?;
    let ids = [
        &row.account,
        &row.payee,
        &row.category,
        &row.transfer_id,
        &row.parent_id,
        &row.schedule,
    ];
    for id in ids.into_iter().flatten() {
        ensure_id(id)?;
    }
    ensure_amount(row.amount)?;
    ensure_notes(row.notes.as_deref())?;
    if row.date.is_some_and(|date| !DAYS.contains(&date)) {
        return Err(ChangeError::Invalid("date must be 1995-01-01 or later"));
    }
    let is_bounded =
        |text: &Option<String>, max: usize| text.as_deref().is_none_or(|text| text.len() <= max);
    if !is_bounded(&row.imported_id, MAX_IMPORTED_CHARS * 4)
        || !is_bounded(&row.imported_payee, MAX_IMPORTED_CHARS * 4)
        || !is_bounded(&row.raw_synced_data, MAX_RAW_BYTES)
        || !is_bounded(&row.error, MAX_RAW_BYTES)
    {
        return Err(ChangeError::Invalid("imported values are too long"));
    }
    if row.sort_order.is_some_and(|order| !order.is_finite()) {
        return Err(ChangeError::Invalid("sort order must be a finite number"));
    }
    Ok(())
}

/// Every column of a row as message values, in a fixed order.
fn cells(row: &StoredTransaction) -> Columns {
    vec![
        ("acct", opt_text(row.account.as_deref())),
        ("date", row.date.map_or(Value::Null, int)),
        ("amount", int(row.amount)),
        ("description", opt_text(row.payee.as_deref())),
        ("category", opt_text(row.category.as_deref())),
        ("notes", opt_text(row.notes.as_deref())),
        ("cleared", flag(row.cleared)),
        ("reconciled", flag(row.reconciled)),
        ("financial_id", opt_text(row.imported_id.as_deref())),
        (
            "imported_description",
            opt_text(row.imported_payee.as_deref()),
        ),
        ("raw_synced_data", opt_text(row.raw_synced_data.as_deref())),
        ("transferred_id", opt_text(row.transfer_id.as_deref())),
        ("isParent", flag(row.is_parent)),
        ("isChild", flag(row.is_child)),
        ("parent_id", opt_text(row.parent_id.as_deref())),
        ("sort_order", row.sort_order.map_or(Value::Null, number)),
        ("schedule", opt_text(row.schedule.as_deref())),
        ("starting_balance_flag", flag(row.starting_balance_flag)),
        ("error", opt_text(row.error.as_deref())),
        ("tombstone", flag(row.tombstone)),
    ]
}

/// Makes one row hold exactly `target`: the columns that differ are written, a row the budget
/// never held is inserted, and a deleted one comes back when `target` is live. It touches no
/// other row: the caller puts a split's parts and a transfer's other half as well. Rows: one
/// insert or one update, or nothing when the row already holds it.
pub async fn put_transaction<C: ConnectionTrait>(
    db: &C,
    target: &StoredTransaction,
) -> Result<Vec<Change>, ChangeError> {
    validate(target)?;
    let wanted = cells(target);
    let Some(stored) = stored_transaction(db, &target.id).await? else {
        // A new row says only what it holds, as a client's insert does.
        let held = wanted.into_iter().filter(|(column, value)| {
            *value != Value::Null && (*column != "tombstone" || target.tombstone)
        });
        return Ok(vec![insert(TABLE, &target.id, held.collect())]);
    };
    let differing: Columns = wanted
        .into_iter()
        .zip(cells(&stored))
        .filter(|(new, old)| new.1 != old.1)
        .map(|(new, _)| new)
        .collect();
    if differing.is_empty() {
        return Ok(Vec::new());
    }
    Ok(vec![update(TABLE, &target.id, differing)])
}
