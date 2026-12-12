use fgbudget_actual_queries::Date;

use crate::base::{ChangeError, ensure_amount, ensure_id, ensure_notes};

/// The gap upstream leaves between transactions added in one batch (server/db/sort.ts).
pub const TRANSACTION_SORT_INCREMENT: f64 = 1024.0;
const MAX_IMPORTED_CHARS: usize = 512;

/// A transaction to add. With `parts` it is a split: the parts must add up to `amount`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewTransaction {
    pub id: String,
    pub account: String,
    pub date: Date,
    /// Minor units; spending is negative.
    pub amount: i64,
    /// A transfer payee makes this a transfer to that payee's account.
    pub payee: Option<String>,
    /// Dropped on a split, in an off-budget account, and on a transfer between two accounts
    /// on the same side of the budget. On an imported crossing, it belongs to the on-budget leg.
    pub category: Option<String>,
    pub notes: Option<String>,
    pub cleared: bool,
    pub imported_id: Option<String>,
    pub imported_payee: Option<String>,
    /// A live schedule assigned by an import rule.
    pub schedule: Option<String>,
    pub parts: Vec<NewPart>,
}

/// One part of a split. Date, account and cleared state come from the parent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewPart {
    pub id: String,
    pub amount: i64,
    /// None takes the parent's payee, as upstream's `makeChild` does.
    pub payee: Option<String>,
    pub category: Option<String>,
    pub notes: Option<String>,
}

// Upstream refuses dates before 1995 (server/aql/schema-helpers.ts).
const FIRST_DAY: i64 = 19_950_101;

pub(crate) fn ensure_date(date: Date) -> Result<(), ChangeError> {
    if date.to_yyyymmdd() < FIRST_DAY {
        return Err(ChangeError::Invalid("date must be 1995-01-01 or later"));
    }
    Ok(())
}

/// What a transaction's own values must hold, wherever it goes. A caller that writes in steps
/// (a new payee, then the transaction) checks this first, so no step is left behind alone.
pub fn ensure_values(
    date: Date,
    amounts: &[i64],
    notes: &[Option<&str>],
) -> Result<(), ChangeError> {
    ensure_date(date)?;
    amounts
        .iter()
        .try_for_each(|amount| ensure_amount(*amount))?;
    notes.iter().try_for_each(|notes| ensure_notes(*notes))
}

fn ensure_imported(value: Option<&str>) -> Result<(), ChangeError> {
    if value.is_some_and(|v| v.is_empty() || v.chars().count() > MAX_IMPORTED_CHARS) {
        return Err(ChangeError::Invalid(
            "imported values must be 1 to 512 characters",
        ));
    }
    Ok(())
}

pub(crate) fn ensure_parts_add_up(amount: i64, parts: &[i64]) -> Result<(), ChangeError> {
    let total = parts
        .iter()
        .try_fold(0_i64, |total, part| total.checked_add(*part));
    if total != Some(amount) {
        return Err(ChangeError::Refused(
            "the parts of a split must add up to its amount",
        ));
    }
    Ok(())
}

impl NewTransaction {
    pub(crate) fn validate(&self) -> Result<(), ChangeError> {
        for id in [&self.id, &self.account] {
            ensure_id(id)?;
        }
        for id in [&self.payee, &self.category, &self.schedule]
            .into_iter()
            .flatten()
        {
            ensure_id(id)?;
        }
        ensure_date(self.date)?;
        ensure_amount(self.amount)?;
        ensure_notes(self.notes.as_deref())?;
        ensure_imported(self.imported_id.as_deref())?;
        ensure_imported(self.imported_payee.as_deref())?;
        for part in &self.parts {
            ensure_id(&part.id)?;
            for id in [&part.payee, &part.category].into_iter().flatten() {
                ensure_id(id)?;
            }
            ensure_amount(part.amount)?;
            ensure_notes(part.notes.as_deref())?;
            if part.id == self.id {
                return Err(ChangeError::Invalid("a part needs an id of its own"));
            }
        }
        if !self.parts.is_empty() {
            let amounts: Vec<i64> = self.parts.iter().map(|p| p.amount).collect();
            ensure_parts_add_up(self.amount, &amounts)?;
        }
        Ok(())
    }
}
