//! The guard against a bridge that names things anew. Imports are matched by the bank's ids
//! alone, so an answer under new ids would import every recent row a second time.

use std::collections::HashSet;

use fgbudget_import::{BankRow, Existing};
use fgbudget_orm::bank_account_link;
use fgbudget_simplefin::Account;

/// Left on the connection and beside the account when the guard holds an import back.
pub(crate) const IDS_CHANGED: &str =
    "The bank bridge now names these accounts differently. Nothing was imported.";

/// Whether the bridge reported accounts and not one of them is a linked one.
pub(crate) fn is_every_account_renamed(
    links: &[bank_account_link::Model],
    accounts: &[Account],
) -> bool {
    let is_linked = |account: &Account| links.iter().any(|link| link.external_id == account.id);
    !accounts.is_empty() && !accounts.iter().any(is_linked)
}

/// What one account's answer looked like when it was held back. Counts only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Renumbered {
    /// Rows the bank reported.
    pub reported: usize,
    /// Of them, rows that repeat a stored import on its day and amount under an unknown id.
    pub repeated: usize,
}

/// A stored row the bank booked: a hold may come back under another id, a booked row not.
fn is_booked_import(row: &Existing) -> bool {
    row.imported_id.is_some() && row.cleared && !row.tombstone && !row.is_child
}

/// Whether the bank's rows are stored imports under new ids: none of their ids is known,
/// while rows of the same day and amount were imported before. One known id clears the
/// answer, and so does an account with no import on those days: a first sync, or new rows.
pub(crate) fn renumbered(existing: &[Existing], rows: &[BankRow]) -> Option<Renumbered> {
    let known: HashSet<&str> = existing
        .iter()
        .filter_map(|row| row.imported_id.as_deref())
        .collect();
    let mut ids = rows.iter().filter_map(|row| row.transaction_id.as_deref());
    if ids.any(|id| known.contains(id)) {
        return None;
    }
    let mut stored: Vec<&Existing> = existing
        .iter()
        .filter(|row| is_booked_import(row))
        .collect();
    let mut repeated = 0;
    for row in rows.iter().filter(|row| row.booked) {
        let same = stored.iter().position(|held| {
            held.amount == row.amount && Some(held.date.as_str()) == row.date.as_deref()
        });
        // Each stored row answers for one bank row: two equal purchases are two rows.
        if let Some(found) = same {
            stored.swap_remove(found);
            repeated += 1;
        }
    }
    (repeated > 0).then_some(Renumbered {
        reported: rows.len(),
        repeated,
    })
}
