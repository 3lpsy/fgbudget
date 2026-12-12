use fgbudget_extractors::{BudgetScope, OpenBudget};
use fgbudget_handlers::AppState;
use fgbudget_handlers_transactions::transactions::bulk::Loaded;
use fgbudget_wire::ProposalActionData;
use fgbudget_wire_meta::ApiError;

use super::{Preview, categories, command, inbox, merges, rules, transactions};

/// What a preview read that its approval writes over, for the kinds that read many rows.
pub(crate) type Held = Option<Loaded>;

/// What approving `action` would change now, with nothing written. Refused exactly where
/// the write it stands for would be, and when it would change nothing.
pub(crate) async fn preview(
    state: &AppState,
    scope: &BudgetScope,
    action: &ProposalActionData,
) -> Result<Preview, ApiError> {
    if let ProposalActionData::BudgetChange { change } = action
        && !crate::budget_changes::is_ledger(change)
    {
        return command::scoped(state, scope, action, change).await;
    }
    if let ProposalActionData::AcceptInbox { item_ids } = action {
        return inbox::accept(state, scope, action, item_ids).await;
    }
    let mut budget = scope.open().await?;
    let (previewed, _) = preview_open(state, &mut budget, action).await?;
    Ok(previewed)
}

/// The same under a budget that is already open, so an approval previews and applies in
/// one hold of the budget. An inbox action has no such preview: the inbox holds it itself.
pub(crate) async fn preview_open(
    state: &AppState,
    budget: &mut OpenBudget<'_>,
    action: &ProposalActionData,
) -> Result<(Preview, Held), ApiError> {
    if let ProposalActionData::SetCategory {
        transaction_ids,
        category_id,
    } = action
    {
        let what = (transaction_ids.as_slice(), category_id.as_deref());
        let (previewed, held) = transactions::set_category(state, budget, action, what).await?;
        return Ok((previewed, Some(held)));
    }
    Ok((preview_alone(state, budget, action).await?, None))
}

// The kinds whose apply reads for itself.
async fn preview_alone(
    state: &AppState,
    budget: &mut OpenBudget<'_>,
    action: &ProposalActionData,
) -> Result<Preview, ApiError> {
    use ProposalActionData as Action;
    match action {
        Action::BudgetChange { change } => command::ledger(state, budget, action, change).await,
        Action::CreateRule { rule } => rules::create(state, budget, action, rule).await,
        Action::UpdateRule { rule_id, rule } => {
            rules::update(state, budget, action, (rule_id, rule)).await
        }
        Action::DeleteRule { rule_id } => rules::delete(state, budget, action, rule_id).await,
        Action::CreateCategory { group_id, name } => {
            categories::create(budget, action, (group_id, name)).await
        }
        Action::RenameCategory { category_id, name } => {
            categories::rename(budget, action, (category_id, name)).await
        }
        Action::MoveCategory {
            category_id,
            group_id,
            before_id,
        } => {
            let place = (
                category_id.as_str(),
                group_id.as_str(),
                before_id.as_deref(),
            );
            categories::relocate(budget, action, place).await
        }
        Action::SetBudgeted {
            month,
            category_id,
            budgeted,
        } => categories::set_budgeted(budget, action, (month, category_id, *budgeted)).await,
        Action::MergeTransactions {
            transaction_id,
            other_id,
        } => merges::merge(budget, action, (transaction_id, other_id)).await,
        Action::LinkTransfer {
            transaction_id,
            other_id,
        } => merges::link(state, budget, action, (transaction_id, other_id)).await,
        Action::CreateTransaction { transaction } => {
            transactions::create_transaction(budget, action, transaction).await
        }
        Action::SetCategory { .. } | Action::AcceptInbox { .. } => {
            Err(ApiError::panic("Internal server error"))
        }
    }
}
