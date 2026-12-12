use fgbudget_auth::Actor;
use fgbudget_extractors::ScopeSettings;
use fgbudget_orm::DbConnection;
use fgbudget_wire::BudgetData;
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::budgets_of;

/// The budget files the actor may open: what `?budget=` can name.
pub async fn handle(
    db: &DbConnection,
    actor: &Actor,
    settings: &ScopeSettings,
) -> Result<ResponseData<Vec<BudgetData>>, ApiError> {
    Ok(ResponseData::from_data(
        budgets_of(db, actor, settings).await?,
    ))
}
