use chrono::Utc;
use fgbudget_actual_queries::category_groups;
use fgbudget_extractors::OpenBudget;
use fgbudget_orm::DbConnection;
use fgbudget_queries::{delete_savings_goal, set_savings_goal};
use fgbudget_wire::SavingsGoalPutData;
use fgbudget_wire_meta::{ApiError, ResponseData};

use crate::errors::read_error;

/// Sets the budget's one savings goal, or removes it. The goal is fgbudget's own and lives
/// beside the budget file: no Actual client sees it and nothing syncs.
pub async fn handle(
    db: &DbConnection,
    budget: &mut OpenBudget<'_>,
    data: SavingsGoalPutData,
) -> Result<ResponseData<()>, ApiError> {
    let file_id = budget.file().id.clone();
    let Some(goal) = data.0 else {
        delete_savings_goal(db, &file_id).await?;
        return Ok(ResponseData::from_data(()));
    };
    let groups = category_groups(budget.db().await?)
        .await
        .map_err(read_error)?;
    let group = groups.iter().find(|group| group.id == goal.group_id);
    let group = group.ok_or_else(|| ApiError::not_found("Category group not found"))?;
    if group.is_income {
        return Err(ApiError::invalid("A savings goal counts an expense group"));
    }
    set_savings_goal(db, &file_id, &goal.group_id, goal.target, Utc::now()).await?;
    Ok(ResponseData::from_data(()))
}
