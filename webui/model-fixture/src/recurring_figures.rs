//! A stored item as the API shows it: names, figures and flags worked out on every read, by
//! the server's rules and the fixture's clock, so a write shows in every answer.
use crate::recurring_rows::{RecurringRow, SuggestionState, annual, cycle_days, monthly};
use crate::seed::clock;
use crate::state::{Outcome, State};
use fgbudget_webui_model::{
    BackendError, Date, Id, RecurringCharge, RecurringDetail, RecurringFlags, RecurringItem,
    RecurringStatus,
};

/// The server's default `missed_grace_days`.
const GRACE_DAYS: i64 = 5;
/// A charge this many days before a date, or later, pays it.
const PAID_WITHIN_DAYS: i64 = 2;
const NEW_DAYS: i64 = 30;

fn days_between(from: Date, to: Date) -> i64 {
    to.days() - from.days()
}

/// What a person should look at today; only an active item carries a flag.
fn flags(row: &RecurringRow, charges: &[RecurringCharge], today: Date) -> RecurringFlags {
    if row.status != RecurringStatus::Active {
        return RecurringFlags::default();
    }
    let cycle = cycle_days(row.cadence);
    let charged_twice = match charges {
        [.., before, last] => days_between(before.date, last.date).abs() < (cycle / 2).max(2),
        _ => false,
    };
    let last = charges.last();
    let price_up = row.price_changes.last().is_some_and(|change| {
        let is_latest = last.is_some_and(|last| last.date == change.date);
        is_latest && change.to.unsigned_abs() > change.from.unsigned_abs()
    });
    let missed = row.next_due.is_some_and(|due| {
        let is_paid = charges
            .iter()
            .any(|charge| days_between(charge.date, due) <= PAID_WITHIN_DAYS);
        days_between(due, today) > GRACE_DAYS && !is_paid
    });
    let since = last.map_or(row.made, |last| last.date);
    RecurringFlags {
        new: (0..=NEW_DAYS).contains(&days_between(row.made, today)),
        price_up,
        charged_twice,
        missed,
        not_seen: days_between(since, today) > cycle * 3,
    }
}

impl State {
    /// The transactions linked to an item that still exist, oldest first.
    pub fn recurring_charges(&self, row: &RecurringRow) -> Vec<RecurringCharge> {
        if row.links.is_empty() {
            return Vec::new();
        }
        let linked = self
            .transactions
            .iter()
            .filter(|tx| row.links.contains(&tx.id));
        let mut found: Vec<RecurringCharge> = linked
            .map(|tx| RecurringCharge {
                id: tx.id.clone(),
                date: tx.date,
                amount: tx.amount,
                category_id: tx.category_id.clone(),
            })
            .collect();
        found.sort_by(|a, b| (a.date, &a.id).cmp(&(b.date, &b.id)));
        found
    }

    fn recurring_payee(&self, row: &RecurringRow) -> Option<String> {
        let name = self.payee_name(row.payee_id.as_deref()?)?;
        Some(name).filter(|name| !name.trim().is_empty())
    }

    /// What an item is called: its own name, else its payee's.
    pub fn recurring_name(&self, row: &RecurringRow) -> String {
        let named = row.name.clone().or_else(|| self.recurring_payee(row));
        named.unwrap_or_else(|| "Recurring payment".to_owned())
    }

    pub fn recurring_item(&self, row: &RecurringRow) -> RecurringItem {
        let charges = self.recurring_charges(row);
        let last = charges.last();
        let amount = row.typical();
        RecurringItem {
            id: row.id.clone(),
            name: self.recurring_name(row),
            payee_id: row.payee_id.clone(),
            payee: self.recurring_payee(row),
            account_id: row.account_id.clone(),
            account: row
                .account_id
                .as_deref()
                .and_then(|id| self.account_name(id)),
            category_id: row.category_id.clone(),
            category: row
                .category_id
                .as_deref()
                .and_then(|id| self.category_name(id)),
            cadence: row.cadence,
            amount,
            amount_low: row.low,
            amount_high: row.high,
            next_due: row.next_due,
            last_charge_date: last.map(|charge| charge.date),
            last_charge_amount: last.map(|charge| charge.amount),
            status: row.status,
            annual: annual(row.cadence, amount),
            monthly: monthly(row.cadence, amount),
            set_aside: row.set_aside,
            any_date: row.any_date,
            origin: row.origin.to_owned(),
            charges: u32::try_from(charges.len()).unwrap_or(u32::MAX),
            flags: flags(row, &charges, clock().today),
        }
    }

    pub fn recurring_detail(&self, id: &str) -> Outcome<RecurringDetail> {
        let row = self.recurring.iter().find(|row| row.id == id);
        let row = row.ok_or(BackendError::NotFound)?;
        Ok(RecurringDetail {
            item: self.recurring_item(row),
            price_changes: row.price_changes.clone(),
        })
    }

    /// The item a transaction is linked to, when it is.
    pub fn recurring_link(&self, transaction_id: &str) -> Option<Id> {
        let mut all = self.recurring.iter();
        let linked = all.find(|row| row.links.iter().any(|id| id == transaction_id));
        linked.map(|row| row.id.clone())
    }

    pub fn open_suggestions(&self) -> u32 {
        let open = self.recurring_suggestions.iter();
        let open = open.filter(|row| row.state == SuggestionState::Open);
        u32::try_from(open.count()).unwrap_or(u32::MAX)
    }
}
