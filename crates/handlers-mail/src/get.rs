use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_wire::MailDetailData;
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::ensure_enabled;
use super::detail::{detail, message};

/// One received message in full.
pub async fn handle(
    state: &AppState,
    scope: &BudgetScope,
    id: &str,
) -> Result<ResponseData<MailDetailData>, ApiError> {
    ensure_enabled(state)?;
    let found = message(state, scope, id).await?;
    Ok(ResponseData::from_data(detail(state, scope, found).await?))
}
