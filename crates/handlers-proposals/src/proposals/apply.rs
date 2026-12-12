use fgbudget_extractors::{BudgetScope, OpenBudget};
use fgbudget_handlers::errors::read_error;
use fgbudget_handlers::{AppState, months};
use fgbudget_handlers_categories as categories;
use fgbudget_handlers_rules as rules;
use fgbudget_handlers_transactions::{inbox, merges, transactions};
use fgbudget_wire::{
    AcceptData, CategoryMoveData, CategoryStoreData, MergeStoreData, MonthCategoryUpdateData,
    NameHiddenUpdateData, ProposalActionData, ProposalUndoData, RuleData, RuleStoreData,
};
use fgbudget_wire_meta::{ApiError, ResponsableData, ResponseData};

use super::preview::{Held, budgeted, category, category_request, follower, month_of, stored_rule};

// A handler that succeeds always answers data.
fn answered<T: ResponsableData>(answer: ResponseData<T>) -> Result<T, ApiError> {
    let data = answer.data;
    data.ok_or_else(|| ApiError::panic("Internal server error"))
}

fn as_entered(rule: RuleData) -> RuleStoreData {
    RuleStoreData {
        r#match: rule.r#match,
        conditions: rule.conditions,
        actions: rule.actions,
    }
}

/// Takes the sure suggestion of each named item. Nothing takes it back as one request.
pub(super) async fn accept_inbox(
    state: &AppState,
    scope: &BudgetScope,
    item_ids: Vec<String>,
) -> Result<Option<ProposalUndoData>, ApiError> {
    let data = AcceptData { ids: item_ids };
    inbox::accept::handle(state.bridge.as_ref(), scope.file(), data).await?;
    Ok(None)
}

/// Makes the change through the handler of the write it stands for, and answers what takes
/// it back. `user_id` is the person who approved: a merge is recorded as theirs. `held` is
/// what the preview of this action read in this same hold of the budget.
pub(super) async fn apply(
    state: &AppState,
    budget: &mut OpenBudget<'_>,
    actor: &fgbudget_auth::Actor,
    (action, held): (ProposalActionData, Held),
) -> Result<Option<ProposalUndoData>, ApiError> {
    let user_id = actor.user_id.as_str();
    use ProposalActionData as Action;
    use ProposalUndoData as Undo;
    Ok(match action {
        Action::BudgetChange { change } => {
            crate::budget_changes::apply_ledger(state, actor, budget, change).await?;
            None
        }
        Action::SetCategory {
            transaction_ids,
            category_id,
        } => {
            let request = category_request(&transaction_ids, category_id.as_deref());
            let done = match held {
                Some(loaded) => transactions::bulk::write(state, budget, request, loaded).await?,
                None => transactions::bulk::handle(state, budget, request).await?,
            };
            let rows = answered(done)?.previous;
            Some(Undo::RestoreTransactions { rows })
        }
        Action::CreateRule { rule } => {
            let made = rules::post::handle(state, budget, rule).await?;
            let rule = answered(made)?;
            rule.recurring_id
                .is_none()
                .then_some(Undo::DeleteRule { rule_id: rule.id })
        }
        Action::UpdateRule { rule_id, rule } => {
            let (old, _) = stored_rule(state, budget, &rule_id).await?;
            let converted = old.recurring_id.is_none()
                && rule.actions.iter().any(|a| {
                    matches!(
                        &a.recurring,
                        Some(fgbudget_wire::RuleRecurringData::Schedule { .. })
                    )
                });
            rules::put::handle(state, budget, &rule_id, rule).await?;
            (!converted).then(|| Undo::RestoreRule {
                rule_id,
                rule: as_entered(old),
            })
        }
        Action::DeleteRule { rule_id } => {
            let (old, _) = stored_rule(state, budget, &rule_id).await?;
            rules::delete::handle(budget, &rule_id).await?;
            // A rule this API cannot write whole does not come back by a request of it.
            old.editable.then(|| Undo::CreateRule {
                rule: as_entered(old),
            })
        }
        Action::CreateCategory { group_id, name } => {
            let data = CategoryStoreData { group_id, name };
            let made = categories::post::handle(budget, data).await?;
            let category_id = answered(made)?.id;
            Some(Undo::DeleteCategory { category_id })
        }
        Action::RenameCategory { category_id, name } => {
            let old = place(budget, &category_id).await?.name;
            let data = NameHiddenUpdateData {
                name: Some(name),
                hidden: None,
            };
            categories::patch::handle(budget, &category_id, data).await?;
            Some(Undo::RenameCategory {
                category_id,
                name: old,
            })
        }
        Action::MoveCategory {
            category_id,
            group_id,
            before_id,
        } => {
            let old = place(budget, &category_id).await?;
            let data = CategoryMoveData {
                group_id,
                before_id,
            };
            categories::post_move::handle(budget, &category_id, data).await?;
            Some(Undo::MoveCategory {
                category_id,
                group_id: old.group_id,
                before_id: old.before_id,
            })
        }
        Action::SetBudgeted {
            month,
            category_id,
            budgeted: amount,
        } => {
            let at = month_of(&month)?;
            let before = budgeted(budget, at, &category_id).await?;
            let data = MonthCategoryUpdateData {
                budgeted: Some(amount),
                carryover: None,
            };
            months::patch_category::handle(budget, at, &category_id, data).await?;
            Some(Undo::SetBudgeted {
                month,
                category_id,
                budgeted: before,
            })
        }
        Action::MergeTransactions {
            transaction_id,
            other_id,
        } => {
            let data = MergeStoreData { other_id };
            let kept =
                merges::merge::handle(&state.db, budget, user_id, &transaction_id, data).await?;
            let transaction_id = answered(kept)?.id;
            Some(Undo::SplitApart { transaction_id })
        }
        Action::LinkTransfer {
            transaction_id,
            other_id,
        } => {
            let data = MergeStoreData { other_id };
            let by = (user_id, &state.merge);
            merges::link_transfer::handle(&state.db, budget, by, &transaction_id, data).await?;
            Some(Undo::SplitApart { transaction_id })
        }
        Action::CreateTransaction { transaction } => {
            let made = transactions::post::handle(budget, transaction).await?;
            let transaction_id = answered(made)?.id;
            Some(Undo::DeleteTransaction { transaction_id })
        }
        Action::AcceptInbox { .. } => return Err(ApiError::panic("Internal server error")),
    })
}

/// Where a category is and what it is called, before a change of either.
struct Place {
    name: String,
    group_id: String,
    before_id: Option<String>,
}

async fn place(budget: &mut OpenBudget<'_>, id: &str) -> Result<Place, ApiError> {
    let groups = fgbudget_actual_queries::category_groups(budget.db().await?).await;
    let groups = groups.map_err(read_error)?;
    let (group, found) = category(&groups, id)?;
    Ok(Place {
        name: found.name.clone(),
        group_id: group.id.clone(),
        before_id: follower(group, id),
    })
}
