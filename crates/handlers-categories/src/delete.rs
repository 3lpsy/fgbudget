use fgbudget_changes::{ChangeError, delete_category};
use fgbudget_extractors::OpenBudget;
use fgbudget_wire_meta::{ApiError, ResponseData};

use fgbudget_handlers::errors::change_error;
use fgbudget_handlers_rules::retargeted;

/// A target of the other kind is the request's mistake here, not the budget's state.
pub fn move_error(error: ChangeError) -> ApiError {
    match error {
        ChangeError::Refused(why) => ApiError::invalid(why),
        other => change_error(other),
    }
}

/// Deletes a category as a client does. With `move_to` its budgets go to that category, its
/// transactions show that category from then on and the rules that set it set that one;
/// without it the transactions are left without one and no rule sets it any more.
pub async fn handle(
    budget: &mut OpenBudget<'_>,
    id: &str,
    move_to: Option<&str>,
) -> Result<ResponseData<()>, ApiError> {
    let now = budget.now();
    let live = budget.db().await?;
    let mut changes = delete_category(live, now, id, move_to)
        .await
        .map_err(move_error)?;
    changes.extend(retargeted(live, &[id.to_owned()], move_to).await?);
    budget.emit(&changes).await?;
    Ok(ResponseData::from_data(()))
}
