//! What the items owe by date: the upcoming list, the summary's totals and a month's
//! commitments by category, by the server's rules and the fixture's clock.
use std::collections::BTreeMap;

use crate::recurring_rows::{RecurringRow, following, monthly, on_or_after};
use crate::seed::clock;
use crate::state::State;
use fgbudget_webui_model::{
    Date, Month, RecurringCadence, RecurringCommitment, RecurringDue, RecurringStatus,
    RecurringSummary,
};

/// More occurrences than a weekly item has in the longest window asked for.
const MOST_OCCURRENCES: usize = 60;

/// An item's dates through `until`: an overdue next one once, then each one from today.
fn occurrences(row: &RecurringRow, today: Date, until: Date) -> Vec<Date> {
    let mut found = Vec::new();
    let mut at = row.next_due;
    // A missed date stays the next one until a charge pays it; the dates it passed are left out.
    if let Some(missed) = at.filter(|next| *next < today) {
        if missed <= until {
            found.push(missed);
        }
        at = on_or_after(row.cadence, row.anchor, today);
    }
    while let Some(due) = at {
        if due > until || found.len() >= MOST_OCCURRENCES {
            break;
        }
        found.push(due);
        at = following(row.cadence, row.anchor, due);
    }
    found
}

/// How many days of its recurrence fall in `first..=last`, paid or not.
fn falls_in(row: &RecurringRow, first: Date, last: Date) -> i64 {
    if row.cadence == RecurringCadence::Other {
        return i64::from(
            row.next_due
                .is_some_and(|due| (first..=last).contains(&due)),
        );
    }
    let mut count = 0;
    let mut at = on_or_after(row.cadence, row.anchor, first);
    while let Some(day) = at {
        if day > last || count >= MOST_OCCURRENCES {
            break;
        }
        count += 1;
        at = following(row.cadence, row.anchor, day);
    }
    i64::try_from(count).unwrap_or(i64::MAX)
}

fn running(rows: &[RecurringRow]) -> impl Iterator<Item = &RecurringRow> {
    rows.iter()
        .filter(|row| row.status == RecurringStatus::Active)
}

impl State {
    fn recurring_due_on(&self, row: &RecurringRow, date: Date) -> RecurringDue {
        RecurringDue {
            item_id: row.id.clone(),
            name: self.recurring_name(row),
            date,
            amount: row.typical(),
            category_id: row.category_id.clone(),
            flags: self.recurring_item(row).flags,
        }
    }

    /// What the active items owe through `days` from `today`, soonest first.
    pub fn recurring_due(&self, today: Date, days: u32) -> Vec<RecurringDue> {
        let until = Date::from_days(today.days() + i64::from(days));
        let mut due: Vec<RecurringDue> = running(&self.recurring)
            .flat_map(|row| {
                let dates = occurrences(row, today, until).into_iter();
                dates.map(move |date| self.recurring_due_on(row, date))
            })
            .collect();
        due.sort_by(|a, b| (a.date, &a.item_id).cmp(&(b.date, &b.item_id)));
        due
    }

    pub fn recurring_summary(&self) -> crate::state::Outcome<RecurringSummary> {
        let net = self.recurring_breakdown().net.ok_or_else(|| {
            fgbudget_webui_model::BackendError::invalid(
                "Recurring totals exceed the supported amount",
            )
        })?;
        let today = clock().today;
        let mut summary = RecurringSummary {
            enabled: true,
            suggestions: self.open_suggestions(),
            monthly: net.monthly,
            annual: net.yearly,
            ..RecurringSummary::default()
        };
        for row in &self.recurring {
            match row.status {
                RecurringStatus::Active => summary.active += 1,
                RecurringStatus::Paused => summary.paused += 1,
                RecurringStatus::Cancelled => summary.cancelled += 1,
                RecurringStatus::Ended => summary.ended += 1,
            }
        }
        for row in running(&self.recurring) {
            let item = self.recurring_item(row);
            summary.flagged += u32::from(item.flags.is_look_needed());
        }
        for due in self.recurring_due(today, 30) {
            summary.due_30_count += 1;
            summary.due_30_amount += due.amount;
            if due.date.days() - today.days() <= 7 {
                summary.due_7_count += 1;
                summary.due_7_amount += due.amount;
            }
        }
        Ok(summary)
    }

    /// Per category, by id: the monthly equivalent of what recurs at least monthly or is set
    /// aside, plus the whole amount of anything else that falls in the month.
    pub fn recurring_commitments(&self, month: Month) -> Vec<RecurringCommitment> {
        let first = Date::clamped(month.year(), month.month(), 1);
        let last = Date::clamped(month.year(), month.month(), 31);
        let today = clock().today;
        let mut found: BTreeMap<&str, RecurringCommitment> = BTreeMap::new();
        for row in running(&self.recurring) {
            let Some(category) = row.category_id.as_deref() else {
                continue;
            };
            let dates = occurrences(row, today, last)
                .into_iter()
                .filter(|date| *date >= first);
            let due = dates.map(|date| self.recurring_due_on(row, date));
            let committed = if row.cadence.is_monthly_or_more() || row.set_aside {
                monthly(row.cadence, row.typical()).unwrap_or(0)
            } else {
                row.typical().saturating_mul(falls_in(row, first, last))
            };
            let entry = found
                .entry(category)
                .or_insert_with(|| RecurringCommitment {
                    category_id: category.to_owned(),
                    committed: 0,
                    due: Vec::new(),
                });
            entry.committed += committed;
            entry.due.extend(due);
        }
        let mut all: Vec<RecurringCommitment> = found.into_values().collect();
        for commitment in &mut all {
            let due = &mut commitment.due;
            due.sort_by(|a, b| (a.date, &a.item_id).cmp(&(b.date, &b.item_id)));
        }
        all.retain(|commitment| commitment.committed != 0 || !commitment.due.is_empty());
        all
    }
}
