use fgbudget_extractors::OpenBudget;
use fgbudget_wire::RuleStoreData;
use fgbudget_wire_meta::{ApiError, ResponseData};

/// Replaces a rule's conditions and actions; its stage stays. A rule that says something this
/// API cannot is refused whole, since replacing it would drop that part.
pub async fn handle(
    state: &fgbudget_handlers::AppState,
    budget: &mut OpenBudget<'_>,
    id: &str,
    data: RuleStoreData,
) -> Result<ResponseData<()>, ApiError> {
    let edit = super::prepare(state, budget, Some(id), &data).await?;
    edit.apply(budget).await?;
    Ok(ResponseData::from_data(()))
}
