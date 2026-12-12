use fgbudget_auth::Actor;
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_wire::BudgetChangeData as C;
use fgbudget_wire_meta::{ApiError, ResponsableData, ResponseData};
use serde_json::{Value as Json, json};
use validator::Validate;

pub(super) fn answer<T: ResponsableData>(result: ResponseData<T>) -> Result<Json, ApiError> {
    let value = serde_json::to_value(
        result
            .data
            .ok_or_else(|| ApiError::panic("Missing result"))?,
    )
    .map_err(|_| ApiError::panic("Cannot encode result"))?;
    Ok(match value {
        Json::Object(_) => value,
        Json::Null => json!({"applied":true}),
        value => json!({"result":value}),
    })
}
pub fn is_ledger(change: &C) -> bool {
    matches!(
        change,
        C::CreateAccount { .. }
            | C::UpdateAccount { .. }
            | C::CloseAccount { .. }
            | C::ReopenAccount { .. }
            | C::ReconcileAccount { .. }
            | C::CreatePayee { .. }
            | C::RenamePayee { .. }
            | C::DeletePayee { .. }
            | C::MergePayees { .. }
            | C::CreateCategoryGroup { .. }
            | C::UpdateCategoryGroup { .. }
            | C::DeleteCategoryGroup { .. }
            | C::MoveCategoryGroup { .. }
            | C::CreateCategory { .. }
            | C::UpdateCategory { .. }
            | C::DeleteCategory { .. }
            | C::MoveCategory { .. }
            | C::SetMonthCategory { .. }
            | C::MoveBudgetedMoney { .. }
            | C::SetBudgetHold { .. }
            | C::ReleaseBudgetHold { .. }
            | C::SetSavingsGoal { .. }
            | C::CreateRule { .. }
            | C::UpdateRule { .. }
            | C::DeleteRule { .. }
            | C::RecordTransaction { .. }
            | C::UpdateTransaction { .. }
            | C::DeleteTransaction { .. }
            | C::EditTransactions { .. }
            | C::IgnoreTransaction { .. }
            | C::RestoreIgnoredTransaction { .. }
            | C::ConfirmCreditPayment { .. }
            | C::MergeTransactions { .. }
            | C::LinkTransfer { .. }
            | C::SplitApartTransactions { .. }
    )
}
pub async fn execute(
    state: &AppState,
    actor: &Actor,
    scope: &BudgetScope,
    change: C,
) -> Result<Json, ApiError> {
    change.validate()?;
    if actor.is_read_only() {
        return Err(ApiError::unauthorized("Write access is required"));
    }
    if is_ledger(&change) {
        let mut budget = scope.open().await?;
        super::ledger::apply(state, actor, &mut budget, change).await
    } else {
        super::scoped::apply(state, actor, scope, change).await
    }
}
