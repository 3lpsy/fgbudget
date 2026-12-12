use fgbudget_actual_math::Month;
use fgbudget_actual_orm::zero_budget_month::Entity;
use fgbudget_actual_queries::{Date, budget_month, ensure_envelope_budget};
use fgbudget_sync_core::Change;
use sea_orm::{ConnectionTrait, EntityTrait};

use crate::base::{ChangeError, ensure_amount, insert, int, update};

const TABLE: &str = "zero_budget_months";

/// Upstream's `holdForNextMonth`: adds to what the month holds, no more than its money to
/// budget and no less than nothing held. With nothing to budget the result is empty, as
/// upstream does nothing. Rows: the month's `zero_budget_months.buffered`.
pub async fn hold_for_next_month<C: ConnectionTrait>(
    db: &C,
    today: Date,
    month: Month,
    amount: i64,
) -> Result<Vec<Change>, ChangeError> {
    ensure_amount(amount)?;
    let to_budget = budget_month(db, month, today).await?.summary.to_budget;
    if to_budget <= 0 {
        return Ok(Vec::new());
    }
    let id = month.to_string();
    let row = Entity::find_by_id(id.as_str()).one(db).await?;
    let held = row
        .as_ref()
        .and_then(|row| row.buffered)
        .unwrap_or_default();
    let added = amount.max(-held).min(to_budget);
    Ok(vec![buffer(row.is_some(), &id, held + added)])
}

/// The month holds exactly `amount`, by hand: what upstream's hold arrives at by adding,
/// written at once. A hold by hand replaces an automatic one. Refused past what the month has
/// to budget once its present hold is released. Rows: the month's
/// `zero_budget_months.buffered`, none when it already is `amount`.
pub async fn set_hold<C: ConnectionTrait>(
    db: &C,
    today: Date,
    month: Month,
    amount: i64,
) -> Result<Vec<Change>, ChangeError> {
    ensure_amount(amount)?;
    if amount <= 0 {
        return Err(ChangeError::Invalid("amount to hold must be positive"));
    }
    let summary = budget_month(db, month, today).await?.summary;
    let room = i128::from(summary.to_budget) + i128::from(summary.held);
    if i128::from(amount) > room {
        return Err(ChangeError::Invalid(
            "a month holds no more than its money to budget",
        ));
    }
    let id = month.to_string();
    let row = Entity::find_by_id(id.as_str()).one(db).await?;
    if row.as_ref().and_then(|row| row.buffered) == Some(amount) {
        return Ok(Vec::new());
    }
    Ok(vec![buffer(row.is_some(), &id, amount)])
}

/// Upstream's `resetHold`. Rows: the month's `zero_budget_months.buffered` = 0.
pub async fn reset_hold<C: ConnectionTrait>(
    db: &C,
    month: Month,
) -> Result<Vec<Change>, ChangeError> {
    ensure_envelope_budget(db).await?;
    let id = month.to_string();
    let exists = Entity::find_by_id(id.as_str()).one(db).await?.is_some();
    Ok(vec![buffer(exists, &id, 0)])
}

fn buffer(exists: bool, id: &str, amount: i64) -> Change {
    let columns = vec![("buffered", int(amount))];
    if exists {
        update(TABLE, id, columns)
    } else {
        insert(TABLE, id, columns)
    }
}
