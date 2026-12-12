use fgbudget_handlers::{AppState, accounts, months};
use fgbudget_handlers_categories as categories;
use fgbudget_handlers_payees as payees;
use fgbudget_handlers_rules as rules;
use fgbudget_handlers_transactions::{merges, transactions};

use super::execute::answer;
use fgbudget_actual_math::Month;
use fgbudget_auth::Actor;
use fgbudget_extractors::OpenBudget;
use fgbudget_wire::BudgetChangeData as C;
use fgbudget_wire_meta::ApiError;
use serde_json::Value as Json;

fn month_of(value: &str) -> Result<Month, ApiError> {
    value
        .parse()
        .map_err(|_| ApiError::invalid("Use YYYY-MM for a budget month"))
}
pub(crate) async fn apply(
    state: &AppState,
    actor: &Actor,
    b: &mut OpenBudget<'_>,
    change: C,
) -> Result<Json, ApiError> {
    match change {
        C::CreateAccount { data } => answer(accounts::post::handle(&state.db, b, data).await?),
        C::UpdateAccount { id, data } => {
            answer(accounts::patch::handle(&state.db, b, &id, data).await?)
        }
        C::CloseAccount { id, data } => answer(accounts::close::handle(b, &id, data).await?),
        C::ReopenAccount { id } => answer(accounts::reopen::handle(b, &id).await?),
        C::ReconcileAccount { id, data } => {
            answer(accounts::reconcile::handle(b, &id, data).await?)
        }
        C::CreatePayee { data } => answer(payees::post::handle(b, data).await?),
        C::RenamePayee { id, data } => answer(payees::put::handle(b, &id, data).await?),
        C::DeletePayee { id } => answer(payees::delete::handle(b, &id).await?),
        C::MergePayees { id, data } => answer(payees::merge::handle(b, &id, data).await?),
        C::CreateCategoryGroup { data } => answer(categories::post_group::handle(b, data).await?),
        C::UpdateCategoryGroup { id, data } => {
            answer(categories::patch_group::handle(b, &id, data).await?)
        }
        C::DeleteCategoryGroup { id, data } => {
            answer(categories::delete_group::handle(b, &id, data.move_to.as_deref()).await?)
        }
        C::MoveCategoryGroup { id, data } => {
            answer(categories::post_group_move::handle(b, &id, data).await?)
        }
        C::CreateCategory { data } => answer(categories::post::handle(b, data).await?),
        C::UpdateCategory { id, data } => answer(categories::patch::handle(b, &id, data).await?),
        C::DeleteCategory { id, data } => {
            answer(categories::delete::handle(b, &id, data.move_to.as_deref()).await?)
        }
        C::MoveCategory { id, data } => answer(categories::post_move::handle(b, &id, data).await?),
        C::SetMonthCategory { month, id, data } => {
            answer(months::patch_category::handle(b, month_of(&month)?, &id, data).await?)
        }
        C::MoveBudgetedMoney { month, data } => {
            answer(months::post_move::handle(b, month_of(&month)?, data).await?)
        }
        C::SetBudgetHold { month, data } => {
            answer(months::put_hold::handle(b, month_of(&month)?, data).await?)
        }
        C::ReleaseBudgetHold { month } => {
            answer(months::delete_hold::handle(b, month_of(&month)?).await?)
        }
        C::SetSavingsGoal { data } => answer(months::put_goal::handle(&state.db, b, data).await?),
        C::CreateRule { data } => answer(rules::post::handle(state, b, data).await?),
        C::UpdateRule { id, data } => answer(rules::put::handle(state, b, &id, data).await?),
        C::DeleteRule { id } => answer(rules::delete::handle(b, &id).await?),
        C::RecordTransaction { id, data } => {
            let id = uuid::Uuid::parse_str(&id)
                .map_err(|_| ApiError::invalid("The new transaction ID must be a UUID"))?;
            answer(transactions::post::create_once(b, data, id).await?)
        }
        C::UpdateTransaction { id, data } => {
            answer(transactions::put::handle(state, b, &id, data).await?)
        }
        C::DeleteTransaction { id } => answer(transactions::delete::handle(state, b, &id).await?),
        C::EditTransactions { data } => answer(transactions::bulk::handle(state, b, data).await?),
        C::IgnoreTransaction { id } => {
            answer(transactions::ignore::ignore(&state.db, b, &id).await?)
        }
        C::RestoreIgnoredTransaction { id } => {
            answer(transactions::ignore::restore(&state.db, b, &id).await?)
        }
        C::ConfirmCreditPayment { id, data } => answer(
            merges::link_transfer::confirm(state, b, (&actor.user_id, &state.merge), &id, data)
                .await?,
        ),
        C::MergeTransactions { id, data } => {
            answer(merges::merge::handle(&state.db, b, &actor.user_id, &id, data).await?)
        }
        C::LinkTransfer { id, data } => answer(
            merges::link_transfer::handle(&state.db, b, (&actor.user_id, &state.merge), &id, data)
                .await?,
        ),
        C::SplitApartTransactions { id } => {
            answer(merges::split_apart::handle(&state.db, b, &actor.user_id, &id).await?)
        }
        _ => Err(ApiError::panic("Unexpected budget operation")),
    }
}
