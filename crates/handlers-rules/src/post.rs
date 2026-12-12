use fgbudget_extractors::OpenBudget;
use fgbudget_wire::{RuleData, RuleStoreData};
use fgbudget_wire_meta::{ApiError, ResponseData};

/// Adds a rule in the default stage, stored as an Actual client stores one.
pub async fn handle(
    state: &fgbudget_handlers::AppState,
    budget: &mut OpenBudget<'_>,
    data: RuleStoreData,
) -> Result<ResponseData<RuleData>, ApiError> {
    let edit = super::prepare(state, budget, None, &data).await?;
    Ok(ResponseData::from_data(edit.apply(budget).await?))
}
