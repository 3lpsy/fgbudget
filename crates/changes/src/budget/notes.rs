use fgbudget_actual_math::Month;
use fgbudget_actual_orm::note::Entity;
use fgbudget_sync_core::Change;
use sea_orm::{ConnectionTrait, EntityTrait};

use crate::base::{ChangeError, Now, insert, text, update};

pub(super) const TO_BUDGET: &str = "To Budget";
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// Upstream's `addMovementNotes`: a line appended to the month's note `budget-YYYY-MM`,
/// `- Reassigned 15.00 from Food → Bills on March 15`, in the client's English default.
pub(super) async fn reassigned_note<C: ConnectionTrait>(
    db: &C,
    now: Now,
    month: Month,
    amount: i64,
    from: &str,
    to: &str,
) -> Result<Change, ChangeError> {
    let id = format!("budget-{month}");
    let existing = Entity::find_by_id(id.as_str()).one(db).await?;
    let before = existing
        .as_ref()
        .and_then(|row| row.note.as_deref())
        .unwrap_or_default();
    let mut note = String::from(before);
    if !note.is_empty() {
        note.push('\n');
    }
    note.push_str(&reassigned_line(now, amount, from, to));
    let columns = vec![("note", text(note))];
    Ok(match existing {
        Some(_) => update("notes", &id, columns),
        None => insert("notes", &id, columns),
    })
}

pub(super) fn reassigned_line(now: Now, amount: i64, from: &str, to: &str) -> String {
    let day = now.today;
    let month = MONTHS[(day.month() as usize).saturating_sub(1) % 12];
    let amount = currency(amount);
    format!(
        "- Reassigned {amount} from {from} → {to} on {month} {:02}",
        day.day()
    )
}

/// Minor units as the client's default number format shows them: `1,234.56`.
pub(super) fn currency(amount: i64) -> String {
    let sign = if amount < 0 { "-" } else { "" };
    let units = amount.unsigned_abs();
    let whole = (units / 100).to_string();
    let mut grouped = String::with_capacity(whole.len() + whole.len() / 3);
    for (index, digit) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    format!("{sign}{grouped}.{:02}", units % 100)
}
