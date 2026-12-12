//! A bridge's own transfer wording on a payee, kept only for the budget's own accounts.

use fgbudget_import::BankRow;
use fgbudget_merge::outside_payee;

/// The rows with each payee a bridge worded as a transfer to or from somebody outside `own`
/// named plainly, so the row imports as a purchase or as income to categorize. What the
/// bank called the payee is kept beside it, as for any row.
pub(crate) fn plainly_named(rows: &[BankRow], own: &[String]) -> Vec<BankRow> {
    let plain = |mut row: BankRow| {
        let payee = row.payee_name.as_deref();
        let outside = payee.and_then(|payee| outside_payee(payee, own));
        if let Some(name) = outside.map(str::to_owned) {
            row.payee_name = Some(name);
        }
        row
    };
    rows.iter().cloned().map(plain).collect()
}
