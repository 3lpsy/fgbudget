use sea_orm::ConnectionTrait;

use crate::QueryError;
use crate::raw::preferences;

/// Why a budget in tracking mode gets no month figures and takes no month writes.
pub const TRACKING_UNSUPPORTED: &str =
    "This budget uses tracking budgeting, which fgbudget does not support yet";

/// Refuses a budget an Actual client keeps in tracking mode: the client reads and writes its
/// months in `reflect_budgets` with other formulas, so envelope figures and rows would be wrong.
pub async fn ensure_envelope_budget<C: ConnectionTrait>(db: &C) -> Result<(), QueryError> {
    // As upstream decides it: tracking only when the row says exactly that.
    let rows = preferences(db, &["budgetType"]).await?;
    if rows.iter().any(|(_, value)| value == "tracking") {
        return Err(QueryError::Unsupported(TRACKING_UNSUPPORTED));
    }
    Ok(())
}
