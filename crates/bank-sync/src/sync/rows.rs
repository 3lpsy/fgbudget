use fgbudget_import::BankRow;
use fgbudget_simplefin::BankTransaction;
use serde_json::json;

const MAX_NAME_CHARS: usize = 255;
const MAX_NOTES_CHARS: usize = 4000;

/// Bank text as a budget stores names: no control characters, trimmed, bounded.
fn clean(text: &str, max: usize) -> String {
    let text: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    text.trim()
        .chars()
        .take(max)
        .collect::<String>()
        .trim()
        .to_owned()
}

/// One mapped bank transaction as the import step takes it. The raw data kept on the row is
/// the mapped transaction, not the provider's whole object.
pub(crate) fn bank_row(row: &BankTransaction) -> BankRow {
    let payee = clean(&row.payee, MAX_NAME_CHARS);
    let notes = row
        .notes
        .as_deref()
        .map(|notes| clean(notes, MAX_NOTES_CHARS))
        .filter(|notes| !notes.is_empty());
    let date = row.date.format("%Y-%m-%d").to_string();
    let raw = json!({
        "id": row.imported_id,
        "account": row.account_external_id,
        "date": date,
        "amount": row.amount_minor,
        "payee": payee,
        "notes": notes,
        "pending": row.is_pending,
    });
    BankRow {
        booked: !row.is_pending,
        amount: row.amount_minor,
        date: Some(date),
        imported_payee: (!payee.is_empty()).then(|| payee.clone()),
        payee_name: Some(payee),
        notes,
        category: None,
        transaction_id: Some(row.imported_id.clone()),
        internal_transaction_id: None,
        provider_account: Some(row.account_external_id.clone()),
        raw_synced_data: raw.to_string(),
    }
}
