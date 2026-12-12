use fgbudget_sync_core::Change;
use sea_orm::ConnectionTrait;

use super::TransactionEdit;
use super::edit::{edit_checked, validate};
use crate::base::{ChangeError, Now};

/// Edits many transactions as one change: each edit is built against the budget as it is,
/// so the rows must not depend on one another's edit. `made` is a payee the same change
/// creates ahead of these rows (`create_payee`), which the budget does not hold yet.
pub async fn edit_transactions<C: ConnectionTrait>(
    db: &C,
    now: Now,
    edits: &[(String, TransactionEdit)],
    made: Option<&str>,
) -> Result<Vec<Change>, ChangeError> {
    let mut changes = Vec::new();
    let mut checked: Option<&TransactionEdit> = None;
    for (id, edit) in edits {
        // A selection mostly carries one edit: what it names is read once, not per row.
        if checked != Some(edit) {
            validate(db, edit, made).await?;
            checked = Some(edit);
        }
        changes.extend(edit_checked(db, now, id, edit).await?);
    }
    Ok(changes)
}
