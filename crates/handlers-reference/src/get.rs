use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_wire::ReferenceDetailData;
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::ensure_enabled;
use super::detail::{detail, document, numeric_dates};

/// One document in full.
pub async fn handle(
    state: &AppState,
    scope: &BudgetScope,
    id: &str,
) -> Result<ResponseData<ReferenceDetailData>, ApiError> {
    let jobs = ensure_enabled(state)?;
    let found = document(state, scope, id).await?;
    let dates = numeric_dates(scope).await?;
    Ok(ResponseData::from_data(
        detail(state, jobs, scope, found, dates).await?,
    ))
}
