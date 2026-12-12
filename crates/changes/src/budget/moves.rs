use fgbudget_actual_math::{GroupFigures, Month, MonthBudget};
use fgbudget_actual_queries::budget_month;
use fgbudget_sync_core::Change;
use sea_orm::ConnectionTrait;

use super::cells::Cells;
use super::notes::reassigned_note;
use crate::base::{ChangeError, Now, ensure_amount, live_category};

/// Where moved money comes from: a category, or the month's money to budget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MoveSource {
    ToBudget,
    Category(String),
}

/// An expense category's live row, refused for an income one.
async fn expense<C: ConnectionTrait>(db: &C, id: &str) -> Result<String, ChangeError> {
    let category = live_category(db, id).await?;
    if category.is_income == Some(1) {
        return Err(ChangeError::Refused(
            "an income category has no budget to move",
        ));
    }
    Ok(category.name.unwrap_or_default())
}

/// Upstream's `transferCategory`: `amount` out of `from`'s budget and, unless `to` is none
/// (back to the money to budget), into `to`'s. Rows: the two `zero_budgets` rows and the
/// month's note with a "Reassigned" line appended.
pub async fn move_budget<C: ConnectionTrait>(
    db: &C,
    now: Now,
    month: Month,
    from: &str,
    to: Option<&str>,
    amount: i64,
) -> Result<Vec<Change>, ChangeError> {
    ensure_amount(amount)?;
    if amount <= 0 {
        return Err(ChangeError::Invalid("amount to move must be positive"));
    }
    if to == Some(from) {
        return Err(ChangeError::Invalid("money must move to another category"));
    }
    let from_name = expense(db, from).await?;
    let to_name = match to {
        Some(to) => Some(expense(db, to).await?),
        None => None,
    };
    let categories: Vec<&str> = std::iter::once(from).chain(to).collect();
    let cells = Cells::load(db, &categories).await?;
    let mut changes = vec![cells.set_amount(month, from, sum(cells.amount(month, from), -amount)?)];
    if let Some(to) = to {
        changes.push(cells.set_amount(month, to, sum(cells.amount(month, to), amount)?));
    }
    let to_name = to_name.as_deref().unwrap_or(super::notes::TO_BUDGET);
    changes.push(reassigned_note(db, now, month, amount, &from_name, to_name).await?);
    Ok(changes)
}

/// Upstream's `transferAvailable` without its cap: `amount` of the month's money to budget
/// goes into `to`'s budget, even past what is left to budget, as typing the larger budget
/// would. Rows: the category's `zero_budgets` row.
pub async fn budget_from_available<C: ConnectionTrait>(
    db: &C,
    month: Month,
    to: &str,
    amount: i64,
) -> Result<Vec<Change>, ChangeError> {
    ensure_amount(amount)?;
    if amount <= 0 {
        return Err(ChangeError::Invalid("amount to move must be positive"));
    }
    expense(db, to).await?;
    let cells = Cells::load(db, &[to]).await?;
    let budgeted = sum(cells.amount(month, to), amount)?;
    Ok(vec![cells.set_amount(month, to, budgeted)])
}

/// Upstream's `coverOverspending`: what `to` overspent this month (or `amount` of it) comes
/// out of `from`'s balance or the money to budget, as far as that reaches. Nothing
/// overspent or nothing to cover with makes the result empty. Rows: the source's
/// `zero_budgets` row (none for the money to budget), the target's, and the month's note.
pub async fn cover_overspending<C: ConnectionTrait>(
    db: &C,
    now: Now,
    month: Month,
    to: &str,
    from: &MoveSource,
    amount: Option<i64>,
) -> Result<Vec<Change>, ChangeError> {
    if let Some(amount) = amount {
        ensure_amount(amount)?;
    }
    let to_name = expense(db, to).await?;
    let figures = budget_month(db, month, now.today).await?;
    let (from_name, left_from) = match from {
        MoveSource::ToBudget => (
            super::notes::TO_BUDGET.to_owned(),
            figures.summary.to_budget,
        ),
        MoveSource::Category(from) if from == to => {
            return Err(ChangeError::Invalid(
                "money must move from another category",
            ));
        }
        MoveSource::Category(from) => (expense(db, from).await?, balance(&figures, from)?),
    };
    let to_cover = match amount {
        Some(amount) => amount
            .checked_neg()
            .ok_or(ChangeError::Invalid("amount out of range"))?,
        None => balance(&figures, to)?,
    };
    if to_cover >= 0 || left_from <= 0 {
        return Ok(Vec::new());
    }
    let covered = to_cover.unsigned_abs().min(left_from.unsigned_abs());
    let covered =
        i64::try_from(covered).map_err(|_| ChangeError::Invalid("amount out of range"))?;
    let mut categories = vec![to];
    if let MoveSource::Category(from) = from {
        categories.push(from);
    }
    let cells = Cells::load(db, &categories).await?;
    let mut changes = Vec::new();
    if let MoveSource::Category(from) = from {
        changes.push(cells.set_amount(month, from, sum(cells.amount(month, from), -covered)?));
    }
    changes.push(cells.set_amount(month, to, sum(cells.amount(month, to), covered)?));
    changes.push(reassigned_note(db, now, month, covered, &from_name, &to_name).await?);
    Ok(changes)
}

/// A category's balance (upstream's `leftover-<id>` cell) in the month.
fn balance(figures: &MonthBudget, id: &str) -> Result<i64, ChangeError> {
    let mut categories = figures.groups.iter().flat_map(|group| match group {
        GroupFigures::Expense(group) => group.categories.as_slice(),
        GroupFigures::Income(_) => &[],
    });
    categories
        .find(|category| category.id == id)
        .map(|category| category.balance)
        .ok_or(ChangeError::NotFound("category in this month"))
}

fn sum(a: i64, b: i64) -> Result<i64, ChangeError> {
    let total = a
        .checked_add(b)
        .ok_or(ChangeError::Invalid("budget out of range"))?;
    ensure_amount(total)?;
    Ok(total)
}
