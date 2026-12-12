use fgbudget_changes::{ChangeError, merge_payees};
use fgbudget_extractors::OpenBudget;
use fgbudget_wire::MergePayeesData;
use fgbudget_wire_meta::{ApiError, ResponseData};

use fgbudget_handlers::errors::change_error;
use fgbudget_handlers::lookup::Lookup;

/// Makes the listed payees one with `id`, as a client's merge does: their transactions and
/// rules show `id`, which keeps its name, and they are deleted.
pub async fn handle(
    budget: &mut OpenBudget<'_>,
    id: &str,
    data: MergePayeesData,
) -> Result<ResponseData<()>, ApiError> {
    let live = budget.db().await?;
    let lookup = Lookup::load(live).await?;
    let Some(target) = lookup.payees.get(id) else {
        return Err(ApiError::not_found("Payee not found"));
    };
    // A payee that stands for an account is not a person or a shop to merge.
    let is_transfer = |payee: &str| {
        let found = lookup.payees.get(payee);
        found.is_some_and(|payee| payee.transfer_account.is_some())
    };
    if target.transfer_account.is_some() || data.payee_ids.iter().any(|payee| is_transfer(payee)) {
        return Err(ApiError::invalid("A transfer payee goes with its account"));
    }
    let changes = merge_payees(live, id, &data.payee_ids).await;
    // The payee merged into exists, so a missing one is in the list: the request's mistake.
    let changes = changes.map_err(|error| match error {
        ChangeError::NotFound(_) => ApiError::invalid("Every payee to merge must exist"),
        other => change_error(other),
    })?;
    budget.emit(&changes).await?;
    Ok(ResponseData::from_data(()))
}
