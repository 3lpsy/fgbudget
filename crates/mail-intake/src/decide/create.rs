use std::collections::HashMap;

use chrono::{DateTime, Utc};
use fgbudget_actual_queries::{accounts, category_groups};
use fgbudget_changes::{NewTransaction, add_transactions, create_payee, new_id};
use fgbudget_mail::Choice;
use fgbudget_mail_read::Reading;
use fgbudget_open_budgets::Lease;
use fgbudget_orm::file;
use fgbudget_writes::{Tz, apply_changes, day_of, millis_of, now_of};

use crate::MailIntakeError;

/// What a transaction made from mail is made of.
pub(crate) struct Made<'a> {
    pub account: String,
    pub amount: i64,
    pub reading: &'a Reading,
    pub choice: &'a Choice,
    pub names: &'a HashMap<String, String>,
}

// The chosen payee while it exists, else the payee named as the merchant, else a new one.
fn payee(made: &Made<'_>) -> (Option<String>, Option<(String, String)>) {
    if let Some(id) = made
        .choice
        .payee_id
        .as_ref()
        .filter(|id| made.names.contains_key(*id))
    {
        return (Some(id.clone()), None);
    }
    let Some(merchant) = made
        .reading
        .merchant
        .as_ref()
        .map(|found| found.value.trim())
    else {
        return (None, None);
    };
    let wanted = merchant.to_lowercase();
    let known = made
        .names
        .iter()
        .filter(|(_, name)| name.to_lowercase() == wanted)
        .map(|(id, _)| id)
        .min();
    match known {
        Some(id) => (Some(id.clone()), None),
        None if merchant.is_empty() => (None, None),
        None => {
            let id = new_id();
            (Some(id.clone()), Some((id, merchant.to_owned())))
        }
    }
}

/// Adds the transaction a message is about, uncleared and without an imported id, so the
/// bank's row joins it when it arrives. A new payee goes in a change of its own first.
pub(crate) async fn create(
    lease: &mut Lease<'_>,
    file: &file::Model,
    (at, zone): (DateTime<Utc>, Tz),
    made: Made<'_>,
) -> Result<String, MailIntakeError> {
    let millis = millis_of(at);
    let now = now_of(zone, at)
        .map_err(|_| MailIntakeError::Invalid("the clock is outside the calendar"))?;
    let day = made.reading.date.as_ref().map(|found| found.value);
    let date = day
        .and_then(|day| day_of(day).ok())
        .ok_or(MailIntakeError::Invalid(
            "the message's day is outside the calendar",
        ))?;
    let budget = lease.budget(file, millis).await?;
    let is_open = accounts(budget.db())
        .await?
        .iter()
        .any(|row| row.id == made.account && !row.closed);
    if !is_open {
        return Err(MailIntakeError::Conflict(
            "The account chosen for this mail is closed or gone",
        ));
    }
    let (payee, new_payee) = payee(&made);
    if let Some((id, name)) = &new_payee {
        let changes = create_payee(id, name)?;
        apply_changes(lease, file, &changes, millis).await?;
    }
    let budget = lease.budget(file, millis).await?;
    let groups = category_groups(budget.db()).await?;
    let category = made.choice.category_id.clone().filter(|wanted| {
        groups.iter().any(|group| {
            group
                .categories
                .iter()
                .any(|category| &category.id == wanted)
        })
    });
    let new = NewTransaction {
        schedule: None,
        id: new_id(),
        account: made.account,
        date,
        amount: made.amount,
        payee,
        category,
        notes: None,
        cleared: false,
        imported_id: None,
        imported_payee: None,
        parts: Vec::new(),
    };
    let changes = add_transactions(budget.db(), now, std::slice::from_ref(&new)).await?;
    apply_changes(lease, file, &changes, millis).await?;
    Ok(new.id)
}
