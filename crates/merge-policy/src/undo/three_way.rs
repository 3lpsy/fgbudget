use fgbudget_changes::StoredTransaction;

/// One row of the kept side after a split-apart: each field the merge wrote goes back to what
/// it was before, unless it was changed again since, in which case the later value stays.
#[allow(clippy::clone_on_copy)]
pub(crate) fn three_way(
    before: &StoredTransaction,
    after: &StoredTransaction,
    current: &StoredTransaction,
) -> StoredTransaction {
    macro_rules! settle {
        ($($field:ident),+) => {
            StoredTransaction {
                $($field: if current.$field == after.$field {
                    before.$field.clone()
                } else {
                    current.$field.clone()
                },)+
                ..current.clone()
            }
        };
    }
    settle!(
        date,
        amount,
        payee,
        category,
        notes,
        cleared,
        imported_id,
        imported_payee,
        raw_synced_data,
        transfer_id,
        is_parent,
        schedule,
        error
    )
}

/// The bank's identity goes back with the row that brought it, whatever was edited since.
pub(crate) fn return_identity(
    row: &mut StoredTransaction,
    before: &StoredTransaction,
    absorbed: &StoredTransaction,
) {
    let is_absorbed = row.imported_id.is_some() && row.imported_id == absorbed.imported_id;
    if is_absorbed {
        row.imported_id = before.imported_id.clone();
        row.imported_payee = before.imported_payee.clone();
        row.raw_synced_data = before.raw_synced_data.clone();
    }
}
