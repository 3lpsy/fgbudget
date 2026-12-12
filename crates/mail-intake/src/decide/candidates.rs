use std::collections::{HashMap, HashSet};

use chrono::{Days, NaiveDate};
use fgbudget_actual_queries::{self as actual, Page, TransactionFilter, transactions};
use fgbudget_mail_read::Reading;
use fgbudget_receipts::matching::Candidate;
use fgbudget_writes::{day_of, naive_day};
use sea_orm::ConnectionTrait;

use crate::{MailIntakeError, MailSettings};

const MAX_CANDIDATES: u32 = 200;

/// Payee names by id, read once for a decision.
pub(crate) async fn payee_names<C: ConnectionTrait>(
    db: &C,
) -> Result<HashMap<String, String>, MailIntakeError> {
    // A transfer payee would make the transaction a transfer.
    Ok(actual::payee_names(db)
        .await?
        .into_iter()
        .filter(|payee| payee.transfer_account.is_none())
        .map(|payee| (payee.id, payee.name))
        .collect())
}

// The amounts a transaction of this message can have, as the budget signs them: the amount
// itself, or for a purchase up to the tolerance more.
fn amounts(amount: i64, tolerance_percent: u32) -> Option<(i64, i64)> {
    if amount < 0 {
        let extra = amount.checked_mul(i64::from(tolerance_percent))? / 100;
        Some((amount.checked_add(extra)?, amount))
    } else if amount > 0 {
        Some((amount, amount))
    } else {
        None
    }
}

fn window(day: NaiveDate, days: u32) -> Option<(NaiveDate, NaiveDate)> {
    let days = Days::new(u64::from(days));
    Some((day.checked_sub_days(days)?, day.checked_add_days(days)?))
}

/// The transactions a message may be about: whole, in the date window and the amount range,
/// and not tied to other mail.
pub(crate) async fn candidates<C: ConnectionTrait>(
    db: &C,
    (amount, reading): (i64, &Reading),
    spoken_for: &HashSet<String>,
    names: &HashMap<String, String>,
    settings: &MailSettings,
) -> Result<Vec<Candidate>, MailIntakeError> {
    let (Some((least, most)), Some(day)) = (
        amounts(amount, settings.match_tolerance_percent),
        reading.date.as_ref().map(|found| found.value),
    ) else {
        return Ok(Vec::new());
    };
    let Some((first, last)) = window(day, settings.match_window_days) else {
        return Ok(Vec::new());
    };
    let (Ok(from), Ok(to)) = (day_of(first), day_of(last)) else {
        return Ok(Vec::new());
    };
    let filter = TransactionFilter {
        from: Some(from),
        to: Some(to),
        min_amount: Some(least),
        max_amount: Some(most),
        ..TransactionFilter::default()
    };
    let page = Page {
        limit: MAX_CANDIDATES,
        after: None,
    };
    let found = transactions(db, &filter, &page).await?.transactions;
    Ok(found
        .into_iter()
        .filter(|row| !row.is_parent && !row.is_child && !spoken_for.contains(&row.id))
        .filter_map(|row| {
            let payee = row.payee.as_ref().and_then(|id| names.get(id)).cloned();
            Some(Candidate {
                date: naive_day(row.date)?,
                amount_minor: row.amount,
                payee: payee.unwrap_or_default(),
                imported_payee: row.imported_payee.unwrap_or_default(),
                id: row.id,
            })
        })
        .collect())
}
