use fgbudget_actual_math::Month;
use fgbudget_actual_queries::{Date, budget_range};
use sea_orm::ConnectionTrait;

use crate::base::ChangeError;

/// Refuses a month before the first one the budget keeps. No client counts what is budgeted
/// there, and a flag set from there on would write a row for every month since.
pub async fn ensure_month_kept<C: ConnectionTrait>(
    db: &C,
    today: Date,
    month: Month,
) -> Result<(), ChangeError> {
    if month < budget_range(db, today).await?.first {
        return Err(ChangeError::Invalid(
            "month is before the first month the budget keeps",
        ));
    }
    Ok(())
}
